package messaging

import (
	"context"
	"fmt"
	"log/slog"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/metric"

	"github.com/example/exampleworker/internal/telemetry"
)

// Message is an encoded event with its destination.
type Message struct {
	// ID lets the broker drop a second publish of the same message.
	ID    string
	Topic string
	Body  []byte
}

// Publisher sends a message and returns after the broker stored it.
type Publisher interface {
	Publish(ctx context.Context, m Message) error
}

// Outbox holds the messages that a transaction announced.
type Outbox interface {
	// Drain locks up to limit messages in order, sends each with publish, and
	// marks the sent ones in the same transaction. It stops at the first error
	// and keeps the rest. Two relays never lock the same message. A crash between
	// a publish and the commit sends the message again.
	Drain(ctx context.Context, limit int, publish func(context.Context, Message) error) (sent int, err error)
}

const (
	relayBatch   = 100
	relayTimeout = 10 * time.Second
)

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
			if err := r.drain(ctx); err != nil && ctx.Err() == nil {
				r.logger.LogAttrs(ctx, slog.LevelWarn, "outbox relay failed", telemetry.ErrorAttrs(err)...)
			}
		}
	}
}

// drain sends full batches until the outbox is empty.
func (r *Relay) drain(ctx context.Context) error {
	for {
		batch, cancel := context.WithTimeout(ctx, relayTimeout)
		sent, err := r.outbox.Drain(batch, relayBatch, r.publish)
		cancel()
		if err != nil {
			return fmt.Errorf("drain the outbox: %w", err)
		}
		if sent < relayBatch {
			return nil
		}
	}
}

func (r *Relay) publish(ctx context.Context, m Message) error {
	outcome := "sent"
	err := r.publisher.Publish(ctx, m)
	if err != nil {
		outcome = "failed"
	}
	r.published.Add(ctx, 1, metric.WithAttributes(
		attribute.String("messaging.destination.name", m.Topic), attribute.String("outcome", outcome)))
	return err //nolint:wrapcheck // the publisher names the topic
}
