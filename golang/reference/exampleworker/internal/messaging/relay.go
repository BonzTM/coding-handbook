package messaging

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/metric"

	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/telemetry"
)

// Message is an encoded event with its destination.
type Message struct {
	// ID lets the broker drop a second publish of the same message.
	ID    string
	Topic string
	Body  []byte
	// DeadLetter is the position of a dead letter in its table, or 0.
	DeadLetter int64
}

// context returns ctx with the names of the event for the log.
func (m Message) context(ctx context.Context) context.Context {
	event, err := events.Parse(m.Body)
	if err != nil {
		event = events.Event{ID: m.ID, Type: m.Topic}
	}
	return withEvent(ctx, event)
}

// Publisher sends messages to the broker.
type Publisher interface {
	// Publish returns after the broker stored the message.
	Publish(ctx context.Context, m Message) error
	// Answers returns an error while the broker cannot store any message.
	Answers(ctx context.Context) error
}

// ErrRefused means that the broker answers and does not take this message.
var ErrRefused = errors.New("the broker refuses the message")

// MaxRefusals is how often the broker may refuse a message. Without a limit, one
// message that can never go out would block every message behind it.
const MaxRefusals = 5

// Outbox holds the messages that a transaction announced.
type Outbox interface {
	// Drain sends up to limit messages in order with publish and removes the sent
	// ones in the same transaction. It stops at the first failure and keeps the
	// rest. It counts each ErrRefused of a message. The last one moves the message
	// to the dead letters, and Drain continues behind it. Only one Drain runs at a
	// time. A crash between a publish and the commit sends the message again.
	Drain(ctx context.Context, limit int, publish func(context.Context, Message) error) (Drained, error)
}

// Drained tells which messages left the outbox.
type Drained struct {
	Sent         int
	DeadLettered []Message
}

const (
	relayBatch = 100
	// batchTime ends a batch early. The commit still has time after it. Without that,
	// a slow broker would undo every batch, and the relay would send it again.
	batchTime  = 10 * time.Second
	commitTime = 5 * time.Second
	// publishTimeout limits one publish, and the question to the broker after it.
	publishTimeout = 3 * time.Second
	// MaxPublishTime is the longest time that a call of publish takes in Drain.
	MaxPublishTime = 2 * publishTimeout
)

var errBatchOver = errors.New("the time of the batch is over")

// Relay publishes the outbox. Run is a runtime.Task.
type Relay struct {
	outbox    Outbox
	publisher Publisher
	interval  time.Duration
	logger    *slog.Logger
	published metric.Int64Counter
}

// NewRelay returns a Relay that looks for messages at each interval.
func NewRelay(outbox Outbox, publisher Publisher, interval time.Duration, logger *slog.Logger, meters metric.MeterProvider) (*Relay, error) {
	published, err := meters.Meter(instrumentation).Int64Counter("catalog.event.published", metric.WithUnit("{event}"))
	if err != nil {
		return nil, fmt.Errorf("register the relay metric: %w", err)
	}
	return &Relay{outbox: outbox, publisher: publisher, interval: interval, logger: logger, published: published}, nil
}

// Run publishes until ctx ends. Messages that remain then go out after the next
// start or from another instance.
func (r *Relay) Run(ctx context.Context) error {
	ticker := time.NewTicker(r.interval)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-ticker.C:
			// publish logged a refusal with the names of its event.
			if err := r.drain(ctx); err != nil && ctx.Err() == nil && !errors.Is(err, ErrRefused) {
				r.logger.LogAttrs(ctx, slog.LevelWarn, "outbox relay failed", telemetry.ErrorAttrs(err)...)
			}
		}
	}
}

// drain sends full batches until the outbox is empty.
func (r *Relay) drain(ctx context.Context) error {
	for {
		end := time.Now().Add(batchTime)
		batch, cancel := context.WithTimeout(ctx, batchTime+MaxPublishTime+commitTime)
		done, err := r.outbox.Drain(batch, relayBatch, func(ctx context.Context, m Message) error {
			if time.Now().After(end) {
				return errBatchOver
			}
			return r.publish(ctx, m)
		})
		cancel()
		for _, m := range done.DeadLettered {
			r.logger.LogAttrs(m.context(ctx), slog.LevelError, "event dead-lettered; the broker refuses it")
		}
		if errors.Is(err, errBatchOver) {
			continue
		}
		if err != nil {
			return fmt.Errorf("drain the outbox: %w", err)
		}
		if done.Sent+len(done.DeadLettered) < relayBatch {
			return nil
		}
	}
}

func (r *Relay) publish(ctx context.Context, m Message) error {
	outcome := "sent"
	err := send(ctx, r.publisher, m)
	switch {
	case errors.Is(err, ErrRefused):
		outcome = "refused"
		r.logger.LogAttrs(m.context(ctx), slog.LevelWarn, "the broker refuses an event", telemetry.ErrorAttrs(err)...)
	case err != nil:
		outcome = "failed"
	}
	r.published.Add(ctx, 1, metric.WithAttributes(
		attribute.String("messaging.destination.name", m.Topic), attribute.String("outcome", outcome)))
	return err
}

// send publishes one message. After a failure it asks the broker, because the error
// alone does not show whether the broker is down or refuses the message. It returns
// ErrRefused only when the broker answers.
func send(ctx context.Context, p Publisher, m Message) error {
	err := within(ctx, func(ctx context.Context) error { return p.Publish(ctx, m) })
	if err == nil || within(ctx, p.Answers) != nil {
		return err
	}
	return fmt.Errorf("%w: %w", ErrRefused, err)
}

func within(ctx context.Context, call func(context.Context) error) error {
	ctx, cancel := context.WithTimeout(ctx, publishTimeout)
	defer cancel()
	return call(ctx)
}
