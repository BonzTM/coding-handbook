package broker_test

import (
	"context"
	"log/slog"
	"testing"
	"time"

	"github.com/nats-io/nats-server/v2/server"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/metric/metricdata"

	"github.com/example/exampleworker/internal/broker"
	"github.com/example/exampleworker/internal/config"
	"github.com/example/exampleworker/internal/messaging"
)

const topic = "widgets.widget.created.v1"

// connect starts a broker in this process and returns a client with a stream.
func connect(t *testing.T) (*broker.NATS, *server.Server) {
	t.Helper()
	srv, err := server.NewServer(&server.Options{Host: "127.0.0.1", Port: server.RANDOM_PORT, JetStream: true, StoreDir: t.TempDir(), NoSigs: true})
	if err != nil {
		t.Fatal(err)
	}
	srv.Start()
	t.Cleanup(func() {
		srv.Shutdown()
		srv.WaitForShutdown()
	})
	if !srv.ReadyForConnections(5 * time.Second) {
		t.Fatal("the test broker did not start")
	}
	client, err := broker.Connect(config.BrokerConfig{URL: srv.ClientURL(), Stream: "EVENTS", Consumer: "test"}, "test", slog.New(slog.DiscardHandler))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := client.Close(context.WithoutCancel(t.Context())); err != nil {
			t.Error(err)
		}
	})
	return client, srv
}

func provisioned(t *testing.T) *broker.NATS {
	t.Helper()
	client, _ := connect(t)
	for range 2 { // a second migration must not fail
		if err := client.Provision(t.Context()); err != nil {
			t.Fatal(err)
		}
	}
	if err := client.Subscribe(t.Context()); err != nil {
		t.Fatal(err)
	}
	return client
}

func receive(t *testing.T, client *broker.NATS, wait time.Duration) messaging.Delivery {
	t.Helper()
	ctx, cancel := context.WithTimeout(t.Context(), wait)
	defer cancel()
	d, err := client.Receive(ctx)
	if err != nil {
		return nil
	}
	return d
}

func publish(t *testing.T, client *broker.NATS, id, body string) {
	t.Helper()
	if err := client.Publish(t.Context(), messaging.Message{ID: id, Topic: topic, Body: []byte(body)}); err != nil {
		t.Fatal(err)
	}
}

func TestRetryDeliversAgainAndAckEndsIt(t *testing.T) {
	client := provisioned(t)
	publish(t, client, "1", "a")
	for attempt := 1; attempt <= 7; attempt++ { // more than the consumer allows, so the broker must not stop earlier
		d := receive(t, client, 5*time.Second)
		if d == nil || d.Topic() != topic || string(d.Body()) != "a" {
			t.Fatalf("delivery %d = %+v", attempt, d)
		}
		if err := d.Return(0); err != nil {
			t.Fatal(err)
		}
	}
	last := receive(t, client, 5*time.Second)
	if last == nil {
		t.Fatal("no delivery after the last retry")
	}
	if err := last.Ack(t.Context()); err != nil {
		t.Fatal(err)
	}
	if again := receive(t, client, 300*time.Millisecond); again != nil {
		t.Errorf("delivery after the acknowledgement: %+v", again)
	}
}

func TestAgeOfTheOldestWaitingMessage(t *testing.T) {
	client := provisioned(t)
	reader := sdkmetric.NewManualReader()
	if err := client.ObserveAge(sdkmetric.NewMeterProvider(sdkmetric.WithReader(reader))); err != nil {
		t.Fatal(err)
	}
	age := func() float64 {
		t.Helper()
		var got metricdata.ResourceMetrics
		if err := reader.Collect(t.Context(), &got); err != nil {
			t.Fatal(err)
		}
		gauge, ok := got.ScopeMetrics[0].Metrics[0].Data.(metricdata.Gauge[float64])
		if !ok {
			t.Fatalf("metrics = %+v", got)
		}
		return gauge.DataPoints[0].Value
	}
	if got := age(); got != 0 {
		t.Errorf("age of an empty stream = %v", got)
	}
	publish(t, client, "1", "a")
	d := receive(t, client, 5*time.Second)
	if d == nil {
		t.Fatal("no delivery")
	}
	if got := age(); got <= 0 {
		t.Errorf("age while a message is in progress = %v", got)
	}
	if err := d.Ack(t.Context()); err != nil {
		t.Fatal(err)
	}
	if got := age(); got != 0 {
		t.Errorf("age after the acknowledgement = %v", got)
	}
}

func TestPublishDropsASecondCopy(t *testing.T) {
	client := provisioned(t)
	publish(t, client, "1", "a")
	publish(t, client, "1", "a")
	publish(t, client, "", "redriven")
	publish(t, client, "", "redriven")
	var got int
	for d := receive(t, client, 5*time.Second); d != nil; d = receive(t, client, 300*time.Millisecond) {
		got++
		if err := d.Ack(t.Context()); err != nil {
			t.Fatal(err)
		}
	}
	if got != 3 {
		t.Errorf("%d deliveries, want one for the ID and two without an ID", got)
	}
}

func TestSubscribeNeedsTheMigration(t *testing.T) {
	client, _ := connect(t)
	if err := client.Subscribe(t.Context()); err == nil {
		t.Error("Subscribe() accepted a stream that does not exist")
	}
}

func TestReadyFollowsTheConnection(t *testing.T) {
	client, srv := connect(t)
	if err := client.Ready(t.Context()); err != nil {
		t.Errorf("connected: %v", err)
	}
	srv.Shutdown()
	srv.WaitForShutdown()
	for deadline := time.Now().Add(5 * time.Second); client.Ready(t.Context()) == nil; time.Sleep(10 * time.Millisecond) {
		if time.Now().After(deadline) {
			t.Fatal("still ready without a broker")
		}
	}
}

func TestAnswersNeedsTheStream(t *testing.T) {
	client, srv := connect(t)
	if err := client.Answers(t.Context()); err == nil {
		t.Error("Answers() without a stream succeeded")
	}
	if err := client.Provision(t.Context()); err != nil {
		t.Fatal(err)
	}
	if err := client.Answers(t.Context()); err != nil {
		t.Errorf("Answers() = %v", err)
	}
	tooLarge := messaging.Message{Topic: topic, Body: make([]byte, 1<<20+1)} // over the default limit of the server
	if err := client.Publish(t.Context(), tooLarge); err == nil {
		t.Error("the broker took a message over its limit")
	}
	if err := client.Answers(t.Context()); err != nil {
		t.Errorf("Answers() after a refusal = %v", err)
	}
	srv.Shutdown()
	srv.WaitForShutdown()
	ctx, cancel := context.WithTimeout(t.Context(), 200*time.Millisecond)
	defer cancel()
	if err := client.Answers(ctx); err == nil {
		t.Error("Answers() without a broker succeeded")
	}
}
