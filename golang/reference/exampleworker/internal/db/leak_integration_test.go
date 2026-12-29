//go:build integration

package db_test

import (
	"context"
	"fmt"
	"log/slog"
	"strings"
	"testing"
	"time"

	noopmetric "go.opentelemetry.io/otel/metric/noop"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/sdk/trace/tracetest"

	"github.com/example/exampleworker/internal/messaging"
	"github.com/example/exampleworker/internal/telemetry"
	"github.com/example/exampleworker/internal/testutil"
)

const customerData = "ada@example.com"

// oneMessage delivers one message and then waits. returned tells that the
// consumer gave it back.
type oneMessage struct {
	body     chan []byte
	returned chan struct{}
}

type delivery struct {
	from *oneMessage
	body []byte
}

func (o *oneMessage) Receive(ctx context.Context) (messaging.Delivery, error) {
	select {
	case body := <-o.body:
		return delivery{o, body}, nil
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

func (delivery) Topic() string               { return "widgets.widget.created.v1" }
func (d delivery) Body() []byte              { return d.body }
func (d delivery) Ack(context.Context) error { return d.Return(0) }

func (d delivery) Return(time.Duration) error {
	close(d.from.returned)
	return nil
}

// consume runs one message through the real consumer and returns every log record
// and span.
func consume(t *testing.T, body string) (logs, spans string) {
	t.Helper()
	d := newDatabase(t)
	store, _ := openIn(t, d, statementTimeout)
	if _, err := openPool(t, d.owner).ExecContext(t.Context(), `
		CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$
		BEGIN
			RAISE EXCEPTION 'refused value %', NEW.name USING DETAIL = NEW.name, HINT = NEW.name, CONSTRAINT = 'entries_refused';
		END $$;
		CREATE TRIGGER refuse BEFORE INSERT ON catalog_entries FOR EACH ROW EXECUTE FUNCTION refuse()`); err != nil {
		t.Fatal(err)
	}
	lines, exported := &testutil.Lines{}, tracetest.NewInMemoryExporter()
	broker := &oneMessage{body: make(chan []byte, 1), returned: make(chan struct{})}
	broker.body <- []byte(body)
	consumer, err := messaging.NewConsumer(messaging.ConsumerDeps{
		Receiver: broker, Inbox: store, DeadLetters: store, Store: openCheck(t, d.app), Workers: 1,
		Logger: telemetry.NewLogger(lines, telemetry.Identity{Service: "exampleworker"}, slog.LevelDebug),
		Tracer: sdktrace.NewTracerProvider(sdktrace.WithSyncer(telemetry.WithoutData(exported))), Meter: noopmetric.NewMeterProvider(),
	})
	if err != nil {
		t.Fatal(err)
	}
	served := make(chan error, 1)
	go func() { served <- consumer.Serve(t.Context()) }()
	select {
	case <-broker.returned:
	case <-time.After(10 * time.Second):
		t.Fatal("the consumer did not settle the message")
	}
	if err := consumer.Stop(t.Context()); err != nil {
		t.Fatal(err)
	}
	if err := <-served; err != nil {
		t.Fatal(err)
	}
	return fmt.Sprint(lines.Records(t)), fmt.Sprintf("%+v", exported.GetSpans())
}

func TestARefusedEventDoesNotLeakItsData(t *testing.T) {
	envelope := `{"specversion":"1.0","id":"1","source":"/widgets","type":"widgets.widget.created.v1","subject":"w1","tenantid":"t1","time":%s,"data":%s}`
	valid := `"2026-01-02T03:04:05Z"`
	for name, tc := range map[string]struct{ body, want string }{
		"database error": {fmt.Sprintf(envelope, valid, `{"name":"`+customerData+`","version":1}`), "SQLSTATE P0001, constraint entries_refused"},
		"wrong time":     {fmt.Sprintf(envelope, `"`+customerData+`"`, `{}`), "envelope has a wrong value at byte"},
		"wrong data":     {fmt.Sprintf(envelope, valid, `{"name":"a","version":"`+customerData+`"}`), "data has a wrong value at byte"},
		"no JSON":        {customerData, "envelope is not valid JSON at byte 0"},
	} {
		t.Run(name, func(t *testing.T) {
			logs, spans := consume(t, tc.body)
			if strings.Contains(logs, customerData) {
				t.Errorf("the log has the data: %s", logs)
			}
			if strings.Contains(spans, customerData) || !strings.Contains(spans, "error.type") {
				t.Errorf("spans = %s", spans)
			}
			if !strings.Contains(logs, tc.want) {
				t.Errorf("the log does not say what happened: %s", logs)
			}
		})
	}
}
