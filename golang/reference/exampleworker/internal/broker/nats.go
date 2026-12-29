// Package broker is the NATS JetStream adapter. It is the only package that
// knows the broker.
package broker

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"time"

	"github.com/nats-io/nats.go"
	"github.com/nats-io/nats.go/jetstream"
	"go.opentelemetry.io/otel/metric"

	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/telemetry"
)

const (
	connectTimeout = 5 * time.Second
	// ackWait covers a wait for the attempt before it on the same subject, its
	// own attempt, and the calls to the store around both.
	ackWait = 2*messaging.AttemptTimeout + 20*time.Second
)

// NATS receives from one durable consumer and publishes to JetStream.
type NATS struct {
	conn     *nats.Conn
	js       jetstream.JetStream
	stream   string
	durable  string
	consumer jetstream.Consumer
}

var (
	_ messaging.Receiver  = (*NATS)(nil)
	_ messaging.Publisher = (*NATS)(nil)
)

// Connect opens the connection. It reconnects without a limit after a loss.
func Connect(cfg config.BrokerConfig, client string, logger *slog.Logger) (*NATS, error) {
	report := func(message string) func(*nats.Conn, error) {
		return func(_ *nats.Conn, err error) {
			if err != nil {
				logger.LogAttrs(context.Background(), slog.LevelWarn, message, telemetry.ErrorAttrs(err)...)
			}
		}
	}
	options := []nats.Option{
		nats.Name(client), nats.Timeout(connectTimeout), nats.MaxReconnects(-1),
		nats.DisconnectErrHandler(report("broker connection lost")),
		nats.ErrorHandler(func(c *nats.Conn, _ *nats.Subscription, err error) { report("broker error")(c, err) }),
	}
	if cfg.CredentialsFile != "" {
		options = append(options, nats.UserCredentials(cfg.CredentialsFile))
	}
	conn, err := nats.Connect(cfg.URL, options...)
	if err != nil {
		return nil, fmt.Errorf("connect to the broker: %w", err)
	}
	js, err := jetstream.New(conn)
	if err != nil {
		conn.Close()
		return nil, fmt.Errorf("open JetStream: %w", err)
	}
	return &NATS{conn: conn, js: js, stream: cfg.Stream, durable: cfg.Consumer}, nil
}

// Provision creates or updates the stream and the durable consumer. The
// migration mode calls it, so the service itself needs no rights for this.
func (n *NATS) Provision(ctx context.Context) error {
	_, err := n.js.CreateOrUpdateStream(ctx, jetstream.StreamConfig{
		Name: n.stream, Subjects: []string{"widgets.>", "catalog.>"}, Storage: jetstream.FileStorage,
		MaxAge: 7 * 24 * time.Hour,
	})
	if err != nil {
		return fmt.Errorf("create the stream: %w", err)
	}
	_, err = n.js.CreateOrUpdateConsumer(ctx, n.stream, jetstream.ConsumerConfig{
		Durable: n.durable, AckPolicy: jetstream.AckExplicitPolicy, FilterSubjects: events.Consumed,
		AckWait: ackWait,
		// The consumer counts the attempts and stores the dead letter. A limit in
		// the broker would drop the message without a record. It would also count
		// the messages that the consumer returned in an outage.
		MaxDeliver: -1,
	})
	if err != nil {
		return fmt.Errorf("create the consumer: %w", err)
	}
	return nil
}

// Subscribe binds to the durable consumer that Provision created.
func (n *NATS) Subscribe(ctx context.Context) error {
	consumer, err := n.js.Consumer(ctx, n.stream, n.durable)
	if err != nil {
		return fmt.Errorf("find the consumer %s of stream %s: %w", n.durable, n.stream, err)
	}
	n.consumer = consumer
	return nil
}

// Ready returns an error while the worker cannot receive. It asks for the consumer,
// because the client notices a silent broker only after minutes.
func (n *NATS) Ready(ctx context.Context) error {
	if _, err := n.consumer.Info(ctx); err != nil {
		return fmt.Errorf("ask for the consumer: %w", err)
	}
	return nil
}

// Answers implements messaging.Publisher. It asks for the stream and not only for
// the connection, because JetStream can be down while the server answers.
func (n *NATS) Answers(ctx context.Context) error {
	if _, err := n.js.Stream(ctx, n.stream); err != nil {
		return fmt.Errorf("ask for the stream: %w", err)
	}
	return nil
}

// Close ends the connection.
func (n *NATS) Close(context.Context) error {
	n.conn.Close()
	return nil
}

// Publish implements messaging.Publisher.
func (n *NATS) Publish(ctx context.Context, m messaging.Message) error {
	msg := &nats.Msg{Subject: m.Topic, Data: m.Body, Header: nats.Header{"Content-Type": {events.ContentType}}}
	var options []jetstream.PublishOpt
	if m.ID != "" {
		options = append(options, jetstream.WithMsgID(m.ID))
	}
	if _, err := n.js.PublishMsg(ctx, msg, options...); err != nil {
		return fmt.Errorf("publish to %s: %w", m.Topic, err)
	}
	return nil
}

// Receive implements messaging.Receiver.
func (n *NATS) Receive(ctx context.Context) (messaging.Delivery, error) {
	for {
		msg, err := n.consumer.Next(jetstream.FetchContext(ctx))
		if errors.Is(err, nats.ErrTimeout) && ctx.Err() == nil {
			continue // no message arrived within one request
		}
		if err != nil {
			return nil, fmt.Errorf("wait for a message: %w", err)
		}
		return delivery{msg}, nil
	}
}

// oldestWaiting returns the age of the oldest message that this consumer did
// not finish. It grows as soon as the worker falls behind or stops.
func (n *NATS) oldestWaiting(ctx context.Context) (time.Duration, error) {
	info, err := n.consumer.Info(ctx)
	if err != nil {
		return 0, fmt.Errorf("read the consumer state: %w", err)
	}
	stream, err := n.js.Stream(ctx, n.stream)
	if err != nil {
		return 0, fmt.Errorf("find the stream: %w", err)
	}
	var oldest time.Duration
	for _, topic := range events.Consumed {
		msg, err := stream.GetMsg(ctx, info.AckFloor.Stream+1, jetstream.WithGetMsgSubject(topic))
		if errors.Is(err, jetstream.ErrMsgNotFound) {
			continue
		}
		if err != nil {
			return 0, fmt.Errorf("read the oldest message: %w", err)
		}
		oldest = max(oldest, time.Since(msg.Time))
	}
	return oldest, nil
}

// ObserveAge publishes the age of the oldest waiting message.
func (n *NATS) ObserveAge(meters metric.MeterProvider) error {
	_, err := meters.Meter("github.com/example/exampleworker/internal/broker").Float64ObservableGauge(
		"catalog.message.age", metric.WithUnit("s"),
		metric.WithFloat64Callback(func(ctx context.Context, o metric.Float64Observer) error {
			age, err := n.oldestWaiting(ctx)
			if err != nil {
				return err
			}
			o.Observe(age.Seconds())
			return nil
		}))
	if err != nil {
		return fmt.Errorf("register the age metric: %w", err)
	}
	return nil
}

type delivery struct{ msg jetstream.Msg }

func (d delivery) Topic() string { return d.msg.Subject() }
func (d delivery) Body() []byte  { return d.msg.Data() }

func (d delivery) Ack(ctx context.Context) error {
	if err := d.msg.DoubleAck(ctx); err != nil {
		return fmt.Errorf("acknowledge: %w", err)
	}
	return nil
}

func (d delivery) Return(delay time.Duration) error {
	if err := d.msg.NakWithDelay(delay); err != nil {
		return fmt.Errorf("ask for a redelivery: %w", err)
	}
	return nil
}
