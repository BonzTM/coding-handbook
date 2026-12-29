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

	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/events"
	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/telemetry"
)

const (
	connectTimeout = 5 * time.Second
	// settleMargin gives the consumer time to settle after an attempt timed out.
	settleMargin = 20 * time.Second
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
		AckWait: messaging.AttemptTimeout + settleMargin,
		// The consumer counts the attempts and stores the dead letter. A limit in
		// the broker would drop the message without a record.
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

// Ready returns an error while the connection is down.
func (n *NATS) Ready(context.Context) error {
	if status := n.conn.Status(); status != nats.CONNECTED {
		return fmt.Errorf("broker connection is %s", status)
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
		meta, err := msg.Metadata()
		if err != nil {
			return nil, fmt.Errorf("read the message metadata: %w", err)
		}
		return delivery{msg: msg, attempt: int(meta.NumDelivered)}, nil //nolint:gosec // a small counter
	}
}

type delivery struct {
	msg     jetstream.Msg
	attempt int
}

func (d delivery) Topic() string { return d.msg.Subject() }
func (d delivery) Body() []byte  { return d.msg.Data() }
func (d delivery) Attempt() int  { return d.attempt }

func (d delivery) Ack(ctx context.Context) error {
	if err := d.msg.DoubleAck(ctx); err != nil {
		return fmt.Errorf("acknowledge: %w", err)
	}
	return nil
}

func (d delivery) Retry(delay time.Duration) error {
	if err := d.msg.NakWithDelay(delay); err != nil {
		return fmt.Errorf("ask for a redelivery: %w", err)
	}
	return nil
}
