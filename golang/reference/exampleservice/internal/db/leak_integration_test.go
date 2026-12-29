//go:build integration

package db_test

import (
	"fmt"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
	"uuid"

	noopmetric "go.opentelemetry.io/otel/metric/noop"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/sdk/trace/tracetest"

	httpapi "github.com/example/exampleservice/internal/api/http"
	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db"
	"github.com/example/exampleservice/internal/telemetry"
	"github.com/example/exampleservice/internal/testutil"
)

const customerData = "ada@example.com"

// The database refuses a request and quotes its data. The data must reach neither
// a log, nor a span, nor the client.
func TestADatabaseErrorDoesNotLeakTheData(t *testing.T) {
	d := newDatabase(t)
	migrate(t, d.owner)
	pool := openPool(t, d.app)
	if _, err := openPool(t, d.owner).ExecContext(t.Context(), `
		CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$
		BEGIN
			RAISE EXCEPTION 'refused value %', NEW.name USING DETAIL = NEW.name, HINT = NEW.name, CONSTRAINT = 'widgets_refused';
		END $$;
		CREATE TRIGGER refuse BEFORE INSERT ON widgets FOR EACH ROW EXECUTE FUNCTION refuse()`); err != nil {
		t.Fatal(err)
	}
	store := db.NewPostgres(pool)
	id := telemetry.Identity{Service: "exampleservice", Version: "v1", Environment: "test"}
	logs, spans := &testutil.Lines{}, tracetest.NewInMemoryExporter()
	server, err := httpapi.New(config.HTTPConfig{RequestTimeout: time.Minute, MaxBodyBytes: 1 << 20, MaxConcurrentRequests: 1}, httpapi.Deps{
		Widgets: core.NewService(store, time.Now, func() string { return uuid.NewV7().String() }), Writes: store,
		Readiness: telemetry.NewReadiness(), Logger: telemetry.NewLogger(logs, id, slog.LevelDebug), Audit: telemetry.NewAuditLogger(logs, id),
		Tracer: sdktrace.NewTracerProvider(sdktrace.WithSyncer(telemetry.WithoutData(spans))), Meter: noopmetric.NewMeterProvider(),
	})
	if err != nil {
		t.Fatal(err)
	}
	req := httptest.NewRequestWithContext(t.Context(), http.MethodPost, "/widgets?email="+customerData, strings.NewReader(`{"name":"`+customerData+`"}`))
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("Idempotency-Key", "k")
	answer := httptest.NewRecorder()
	server.Handler.ServeHTTP(answer, req)

	if answer.Code != http.StatusInternalServerError || len(spans.GetSpans()) == 0 {
		t.Fatalf("status = %d with %d spans, want a refusal of the database", answer.Code, len(spans.GetSpans()))
	}
	records := fmt.Sprint(logs.Records(t))
	for where, text := range map[string]string{"log": records, "spans": fmt.Sprintf("%+v", spans.GetSpans()), "answer": answer.Body.String()} {
		if strings.Contains(text, customerData) {
			t.Errorf("the %s has the data: %s", where, text)
		}
	}
	if !strings.Contains(records, "SQLSTATE P0001, constraint widgets_refused") {
		t.Errorf("the log does not say what happened: %s", records)
	}
}

// The server quotes a value of the wrong type, and the client quotes one that it
// cannot convert.
func TestARefusedValueDoesNotLeak(t *testing.T) {
	d := newDatabase(t)
	migrate(t, d.owner)
	pool := openPool(t, d.app)
	_, server := db.NewPostgres(pool).Get(t.Context(), "t", customerData)
	var number int
	client := pool.QueryRowContext(t.Context(), "SELECT $1::text", customerData).Scan(&number)
	if client == nil || !strings.Contains(client.Error(), customerData) {
		t.Fatalf("Scan() error = %v, and the test needs one with the data", client)
	}
	for name, err := range map[string]error{"server": server, "client": db.Failed("read the widget", client)} {
		if err == nil || strings.Contains(fmt.Sprint(err, telemetry.ErrorAttrs(err)), customerData) {
			t.Errorf("%s: error = %v", name, err)
		}
	}
}
