// Package messaging delivers events exactly once in effect: it consumes with an
// inbox and publishes from an outbox. The rules are in platform/events.md.
package messaging

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"math/rand/v2"
	"sync"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/telemetry"
)

const (
	// AttemptTimeout ends one attempt. It is shorter than the grace period of the
	// shutdown, so a shutdown does not interrupt an attempt.
	AttemptTimeout = 10 * time.Second
	// receivePause limits the loop when the broker does not answer.
	receivePause = time.Second
)

// retryCeilings are the longest waits before attempts 2 to 5.
var retryCeilings = []time.Duration{time.Second, 4 * time.Second, 16 * time.Second, time.Minute}

// Delivery is one message that the broker handed to this process.
type Delivery interface {
	Topic() string
	Body() []byte
	// Attempt is 1 for the first delivery.
	Attempt() int
	// Ack removes the message from the broker.
	Ack(ctx context.Context) error
	// Retry asks the broker to deliver the message again after the delay.
	Retry(delay time.Duration) error
}

// Receiver waits for the next message until ctx ends.
type Receiver interface {
	Receive(ctx context.Context) (Delivery, error)
}

// Inbox runs a change once for each event.
type Inbox interface {
	// ProcessOnce records the event and runs apply in one transaction. It returns
	// duplicate=true, without a call of apply, when the event has a record. An
	// error of apply removes the record, so the next delivery runs apply again.
	//
	// One method owns the transaction on purpose. With two methods, an
	// implementation could keep the record of a failed change and lose the event.
	ProcessOnce(ctx context.Context, source, id string, apply func(context.Context, core.Tx) error) (duplicate bool, err error)
}

// Failure classes of a dead letter.
const (
	ClassInvalid   = "invalid"
	ClassPermanent = "permanent"
	ClassExhausted = "exhausted"
)

// DeadLetter is a message that the consumer gave up on.
type DeadLetter struct {
	Topic    string
	Body     []byte
	Class    string
	Reason   string
	Attempts int
}

// DeadLetters stores dead letters until an operator sends them again.
type DeadLetters interface {
	Store(ctx context.Context, d DeadLetter) error
}

// Consumer handles deliveries. It implements runtime.Server.
type Consumer struct {
	receiver    Receiver
	inbox       Inbox
	deadLetters DeadLetters
	workers     int
	logger      *slog.Logger
	tracer      trace.Tracer
	processed   metric.Int64Counter
	duration    metric.Float64Histogram

	stopping chan struct{}
	stop     sync.Once
	stopped  chan struct{}
}

// ConsumerDeps are the collaborators of a Consumer.
type ConsumerDeps struct {
	Receiver    Receiver
	Inbox       Inbox
	DeadLetters DeadLetters
	// Workers is the number of messages that are processed at the same time.
	Workers int
	Logger  *slog.Logger
	Tracer  trace.TracerProvider
	Meter   metric.MeterProvider
}

// NewConsumer returns a Consumer.
func NewConsumer(d ConsumerDeps) (*Consumer, error) {
	meter := d.Meter.Meter("github.com/example/exampleworker/internal/messaging")
	processed, err1 := meter.Int64Counter("catalog.message.processed", metric.WithUnit("{message}"))
	duration, err2 := meter.Float64Histogram("messaging.process.duration", metric.WithUnit("s"))
	if err := errors.Join(err1, err2); err != nil {
		return nil, fmt.Errorf("register the consumer metrics: %w", err)
	}
	return &Consumer{
		receiver: d.Receiver, inbox: d.Inbox, deadLetters: d.DeadLetters, workers: d.Workers, logger: d.Logger,
		tracer:    d.Tracer.Tracer("github.com/example/exampleworker/internal/messaging"),
		processed: processed, duration: duration,
		stopping: make(chan struct{}), stopped: make(chan struct{}),
	}, nil
}

// Serve processes messages until Stop. The end of ctx cancels the attempts.
func (c *Consumer) Serve(ctx context.Context) error {
	defer close(c.stopped)
	receive, cancel := context.WithCancel(ctx)
	defer cancel()
	go func() {
		<-c.stopping
		cancel()
	}()
	var workers sync.WaitGroup
	for range c.workers {
		workers.Go(func() { c.work(ctx, receive) })
	}
	workers.Wait()
	return nil
}

// Stop stops receiving and waits for the messages in progress.
func (c *Consumer) Stop(ctx context.Context) error {
	c.stop.Do(func() { close(c.stopping) })
	select {
	case <-c.stopped:
		return nil
	case <-ctx.Done():
		return fmt.Errorf("stop the consumer: %w", ctx.Err())
	}
}

func (c *Consumer) work(ctx, receive context.Context) {
	for receive.Err() == nil {
		delivery, err := c.receiver.Receive(receive)
		if err == nil {
			c.handle(ctx, delivery)
			continue
		}
		if receive.Err() != nil {
			return
		}
		c.warn(ctx, "receive failed", err)
		select {
		case <-receive.Done():
		case <-time.After(receivePause):
		}
	}
}

// handle runs one attempt and settles the message.
func (c *Consumer) handle(ctx context.Context, d Delivery) {
	start := time.Now()
	event, parseErr := events.Parse(d.Body())
	ctx, span := c.tracer.Start(event.Context(ctx), "process "+d.Topic(),
		trace.WithSpanKind(trace.SpanKindConsumer),
		trace.WithAttributes(attribute.String("messaging.message.id", event.ID), attribute.Int("messaging.delivery.attempt", d.Attempt())))
	defer span.End()

	outcome := "processed"
	err := parseErr
	if err == nil {
		var duplicate bool
		if duplicate, err = c.attempt(ctx, event); duplicate {
			outcome = "duplicate"
		}
	}
	if err != nil {
		span.RecordError(err)
		span.SetStatus(codes.Error, "attempt failed")
		outcome = c.settleFailure(ctx, d, event, err)
	} else if err := d.Ack(ctx); err != nil {
		// The broker delivers the message again and the inbox drops it.
		c.warn(ctx, "acknowledge failed", err)
	}
	labels := metric.WithAttributes(attribute.String("messaging.destination.name", d.Topic()), attribute.String("outcome", outcome))
	c.processed.Add(ctx, 1, labels)
	c.duration.Record(ctx, time.Since(start).Seconds(), labels)
}

// attempt applies the event within the attempt timeout. A panic is a failed
// attempt, so one bad message cannot stop the process.
func (c *Consumer) attempt(ctx context.Context, e events.Event) (duplicate bool, err error) {
	defer func() {
		if cause := recover(); cause != nil {
			err = fmt.Errorf("handler panicked: %v", cause)
		}
	}()
	change, err := e.Decode()
	if err != nil {
		return false, err
	}
	ctx, cancel := context.WithTimeout(ctx, AttemptTimeout)
	defer cancel()
	return c.inbox.ProcessOnce(ctx, e.Source, e.ID, func(ctx context.Context, tx core.Tx) error {
		return core.Apply(ctx, tx, change)
	})
}

// settleFailure asks for a retry or stores a dead letter. It acknowledges the
// message only after the dead letter is stored.
func (c *Consumer) settleFailure(ctx context.Context, d Delivery, e events.Event, cause error) string {
	class := classify(cause, d.Attempt())
	attrs := append(telemetry.ErrorAttrs(cause),
		slog.String("message_id", e.ID), slog.String("topic", d.Topic()), slog.Int("attempt", d.Attempt()))
	if class == "" {
		delay := retryDelay(d.Attempt())
		c.logger.LogAttrs(ctx, slog.LevelWarn, "attempt failed; the broker delivers the message again",
			append(attrs, slog.String("delay", delay.String()))...)
		c.retry(ctx, d, delay)
		return "retry"
	}
	letter := DeadLetter{Topic: d.Topic(), Body: d.Body(), Class: class, Reason: cause.Error(), Attempts: d.Attempt()}
	if err := c.deadLetters.Store(ctx, letter); err != nil {
		c.warn(ctx, "dead letter not stored; the broker delivers the message again", err)
		c.retry(ctx, d, retryDelay(len(retryCeilings)))
		return "retry"
	}
	c.logger.LogAttrs(ctx, slog.LevelError, "message dead-lettered", append(attrs, slog.String("class", class))...)
	if err := d.Ack(ctx); err != nil {
		c.warn(ctx, "acknowledge failed", err)
	}
	return "dead_lettered"
}

// retry does nothing more on an error, because the broker delivers a message
// again when its acknowledgement does not arrive in time.
func (c *Consumer) retry(ctx context.Context, d Delivery, delay time.Duration) {
	if err := d.Retry(delay); err != nil {
		c.warn(ctx, "retry request failed", err)
	}
}

func (c *Consumer) warn(ctx context.Context, message string, err error) {
	c.logger.LogAttrs(ctx, slog.LevelWarn, message, telemetry.ErrorAttrs(err)...)
}

// classify returns the class of a dead letter, or "" for a retry.
func classify(err error, attempt int) string {
	switch {
	case errors.Is(err, events.ErrInvalid):
		return ClassInvalid
	case errors.Is(err, core.ErrRejected):
		return ClassPermanent
	case attempt > len(retryCeilings):
		return ClassExhausted
	default:
		return ""
	}
}

// retryDelay returns a random wait up to the ceiling for the attempt that
// failed. The full range spreads the retries of many messages.
func retryDelay(failedAttempt int) time.Duration {
	ceiling := retryCeilings[min(max(failedAttempt, 1), len(retryCeilings))-1]
	return rand.N(ceiling) //nolint:gosec // the wait is not a secret
}
