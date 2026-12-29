// Package messaging delivers events exactly once in effect: it consumes with an
// inbox and publishes from an outbox. The rules are in platform/events.md.
package messaging

import (
	"context"
	"errors"
	"fmt"
	"hash/fnv"
	"log/slog"
	"sync"
	"sync/atomic"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/exampleworker/internal/core"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/telemetry"
)

const instrumentation = "github.com/example/exampleworker/internal/messaging"

// receivePause limits the loop when the broker does not answer.
const receivePause = time.Second

// durationBounds are the boundaries of the semantic conventions for a duration
// in seconds. The default of the SDK starts at 0, 5 and 10.
var durationBounds = []float64{0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10}

// Delivery is one message that the broker handed to this process.
type Delivery interface {
	Topic() string
	Body() []byte
	// Ack removes the message from the broker.
	Ack(ctx context.Context) error
	// Return gives the message back. The broker delivers it again after the delay.
	Return(delay time.Duration) error
}

// Receiver waits for the next message until ctx ends.
type Receiver interface {
	Receive(ctx context.Context) (Delivery, error)
}

// Inbox counts the attempts of each event and runs its change once.
type Inbox interface {
	// Count adds one attempt and returns the new number, in its own transaction.
	// Call it before the work, so a crash of the process counts too.
	Count(ctx context.Context, source, id string) (attempt int, processed bool, err error)
	// TakeBack removes one attempt that an outage ended.
	TakeBack(ctx context.Context, source, id string) error
	// ProcessOnce marks the event and runs apply in one transaction. It returns
	// duplicate=true, without a call of apply, when the event has the mark. An
	// error of apply removes the mark, so the next delivery runs apply again.
	//
	// One method owns the transaction on purpose. With two methods, an
	// implementation could keep the mark of a failed change and lose the event.
	ProcessOnce(ctx context.Context, source, id string, apply func(context.Context, core.Tx) error) (duplicate bool, err error)
}

// Pinger reports whether the store answers. It must not wait for a connection of the
// work, or a busy worker looks like an outage.
type Pinger interface {
	Ping(ctx context.Context) error
}

// message is a parsed delivery on its way to a worker.
type message struct {
	delivery Delivery
	event    events.Event
	invalid  error
}

// Consumer handles deliveries. It implements runtime.Server.
//
// One loop receives and hands each message to the worker of its subject, so two
// events of one subject never run at the same time in this process. The same
// loop stops receiving while the store is down.
type Consumer struct {
	receiver    Receiver
	inbox       Inbox
	deadLetters DeadLetters
	store       Pinger
	workers     []chan message
	logger      *slog.Logger
	tracer      trace.Tracer
	processed   metric.Int64Counter
	duration    metric.Float64Histogram

	outage    atomic.Bool
	mu        sync.Mutex
	uncounted []events.Event // attempts to take back after the outage

	stopping chan struct{}
	stop     sync.Once
	stopped  chan struct{}
}

// ConsumerDeps are the collaborators of a Consumer.
type ConsumerDeps struct {
	Receiver    Receiver
	Inbox       Inbox
	DeadLetters DeadLetters
	Store       Pinger
	// Workers is the number of subjects that are processed at the same time.
	Workers int
	Logger  *slog.Logger
	Tracer  trace.TracerProvider
	Meter   metric.MeterProvider
}

// NewConsumer returns a Consumer.
func NewConsumer(d ConsumerDeps) (*Consumer, error) {
	c := &Consumer{
		receiver: d.Receiver, inbox: d.Inbox, deadLetters: d.DeadLetters, store: d.Store, logger: d.Logger,
		workers:  make([]chan message, d.Workers),
		tracer:   d.Tracer.Tracer(instrumentation),
		stopping: make(chan struct{}), stopped: make(chan struct{}),
	}
	for i := range c.workers {
		c.workers[i] = make(chan message)
	}
	meter := d.Meter.Meter(instrumentation)
	var err1, err2, err3 error
	c.processed, err1 = meter.Int64Counter("catalog.message.processed", metric.WithUnit("{message}"))
	c.duration, err2 = meter.Float64Histogram("messaging.process.duration", metric.WithUnit("s"),
		metric.WithExplicitBucketBoundaries(durationBounds...))
	_, err3 = meter.Int64ObservableGauge("catalog.consumer.paused", metric.WithInt64Callback(c.observePause))
	if err := errors.Join(err1, err2, err3); err != nil {
		return nil, fmt.Errorf("register the consumer metrics: %w", err)
	}
	return c, nil
}

// Serve processes messages until Stop. The end of ctx cancels the attempts.
func (c *Consumer) Serve(ctx context.Context) error {
	defer close(c.stopped)
	receive, cancel := context.WithCancel(ctx)
	defer cancel()
	go func() {
		select {
		case <-c.stopping:
		case <-receive.Done():
		}
		cancel()
	}()
	var workers sync.WaitGroup
	for _, inbound := range c.workers {
		workers.Go(func() {
			for m := range inbound {
				c.handle(ctx, m)
			}
		})
	}
	c.dispatch(receive)
	for _, inbound := range c.workers {
		close(inbound)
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

// dispatch hands each message to the worker of its subject until ctx ends. It
// waits while that worker is busy, so the process holds at most one message
// more than it has workers.
func (c *Consumer) dispatch(ctx context.Context) {
	for {
		c.awaitStore(ctx)
		if ctx.Err() != nil {
			return
		}
		delivery, err := c.receiver.Receive(ctx)
		if err != nil {
			c.pauseAfter(ctx, err)
			continue
		}
		event, invalid := events.Parse(delivery.Body())
		select {
		case c.workers[c.partition(event)] <- message{delivery, event, invalid}:
		case <-ctx.Done():
			c.giveBack(withEvent(ctx, event), delivery, 0)
			return
		}
	}
}

func (c *Consumer) partition(e events.Event) int {
	h := fnv.New32a()
	_, _ = h.Write([]byte(e.TenantID + "\x00" + e.Subject)) // a hash never fails
	return int(h.Sum32() % uint32(len(c.workers)))          //nolint:gosec // the number of workers is small
}

func (c *Consumer) pauseAfter(ctx context.Context, err error) {
	if ctx.Err() != nil {
		return
	}
	c.warn(ctx, "receive failed", err)
	select {
	case <-ctx.Done():
	case <-time.After(receivePause):
	}
}

// handle runs one attempt and settles the message.
func (c *Consumer) handle(ctx context.Context, m message) {
	start := time.Now()
	topic := m.delivery.Topic()
	ctx = withEvent(ctx, m.event)
	ctx, span := c.tracer.Start(m.event.Context(ctx), "process "+topic,
		trace.WithSpanKind(trace.SpanKindConsumer), trace.WithAttributes(attribute.String("messaging.message.id", m.event.ID)))
	defer span.End()
	outcome, err := c.process(ctx, m)
	if err != nil {
		// The text of an error stays in the log.
		span.SetAttributes(attribute.String("error.type", telemetry.ErrorType(err)), attribute.String("outcome", outcome))
		span.SetStatus(codes.Error, "")
	}
	labels := metric.WithAttributes(attribute.String("messaging.destination.name", topic), attribute.String("outcome", outcome))
	c.processed.Add(ctx, 1, labels)
	c.duration.Record(ctx, time.Since(start).Seconds(), labels)
}

// withEvent puts the names of the event into every log record. A message that is not
// an event has none.
func withEvent(ctx context.Context, e events.Event) context.Context {
	if e.ID == "" {
		return ctx
	}
	return telemetry.WithFields(ctx,
		slog.String("event_id", e.ID), slog.String("event_type", e.Type), slog.String("event_subject", e.Subject))
}

// acknowledge only warns on an error. The broker then delivers the message
// again, and the inbox drops it.
func (c *Consumer) acknowledge(ctx context.Context, d Delivery) {
	if err := d.Ack(ctx); err != nil {
		c.warn(ctx, "acknowledge failed", err)
	}
}

// giveBack only warns on an error. The broker delivers a message again when its
// acknowledgement does not arrive in time.
func (c *Consumer) giveBack(ctx context.Context, d Delivery, delay time.Duration) {
	if err := d.Return(delay); err != nil {
		c.warn(ctx, "return failed", err)
	}
}

func (c *Consumer) warn(ctx context.Context, text string, err error) {
	c.logger.LogAttrs(ctx, slog.LevelWarn, text, telemetry.ErrorAttrs(err)...)
}
