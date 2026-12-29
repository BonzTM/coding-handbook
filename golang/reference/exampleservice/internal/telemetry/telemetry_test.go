package telemetry_test

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"net"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"
	"testing/synctest"
	"time"

	"github.com/example/exampleservice/internal/telemetry"
	"github.com/example/exampleservice/internal/testutil"
)

var id = telemetry.Identity{Service: "svc", Version: "v1", Environment: "test"}

// refusal has the methods of a driver error whose text quotes a value.
type refusal struct{}

func (refusal) Error() string    { return `ERROR: invalid input "ada@example.com" (SQLSTATE 22P02)` }
func (refusal) SQLState() string { return "22P02" }

func TestErrorAttrsHideTheTextOfADatabase(t *testing.T) {
	got := fmt.Sprint(telemetry.ErrorAttrs(fmt.Errorf("write the entry: %w", refusal{})))
	if strings.Contains(got, "ada@example.com") || !strings.Contains(got, "write the entry: SQLSTATE 22P02") {
		t.Errorf("attributes = %s", got)
	}
}

func TestFieldsOfTheContext(t *testing.T) {
	var lines testutil.Lines
	logger := telemetry.NewLogger(&lines, telemetry.Identity{}, slog.LevelInfo)
	outer := telemetry.WithFields(t.Context(), slog.String("event_id", "e1"))
	logger.InfoContext(telemetry.WithFields(outer, slog.String("event_type", "a")), "inner")
	logger.InfoContext(outer, "outer")
	records := lines.Records(t)
	if records[0]["event_id"] != "e1" || records[0]["event_type"] != "a" || records[1]["event_id"] != "e1" || records[1]["event_type"] != nil {
		t.Errorf("records = %v", records)
	}
}

func TestPanicText(t *testing.T) {
	var empty []int
	for want, cause := range map[string]func(){
		"a bug": func() { panic("a bug") },
		"runtime error: index out of range [0] with length 0": func() { _ = empty[0] },
		"panic with a telemetry_test.refusal":                 func() { panic(refusal{}) },
	} {
		func() {
			defer func() {
				if got := telemetry.PanicText(recover()); got != want {
					t.Errorf("PanicText() = %q, want %q", got, want)
				}
			}()
			cause()
		}()
	}
}

func TestErrorRecord(t *testing.T) {
	lines := &testutil.Lines{}
	logger := telemetry.NewLogger(lines, id, slog.LevelInfo)
	ctx := telemetry.WithRequestID(t.Context(), "req-1")
	logger.With("task", "purge").LogAttrs(ctx, slog.LevelError, "task failed", telemetry.ErrorAttrs(fmt.Errorf("purge: %w", errors.New("boom")))...)
	got := lines.Records(t)[0]
	for field, want := range map[string]any{
		"level": "error", "message": "task failed", "service": "svc", "version": "v1", "environment": "test",
		"request_id": "req-1", "task": "purge", "error_type": "*errors.errorString", "error_message": "purge: boom",
	} {
		if got[field] != want {
			t.Errorf("%s = %v, want %v", field, got[field], want)
		}
	}
	if stamp, ok := got["timestamp"].(string); !ok || !strings.HasSuffix(stamp, "Z") {
		t.Errorf("timestamp = %v, want UTC", got["timestamp"])
	}
}

func TestReadinessCachesAndBoundsTheCheck(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		var calls int
		var failure error
		r := telemetry.NewReadiness(func(ctx context.Context) error {
			calls++
			if failure != nil {
				<-ctx.Done() // a dependency that does not answer
			}
			return failure
		})
		if r.Ready(t.Context()) {
			t.Error("ready before the start")
		}
		r.Started()
		for range 2 {
			if !r.Ready(t.Context()) {
				t.Error("not ready after the start")
			}
		}
		if calls != 1 {
			t.Errorf("two probes made %d checks, want 1", calls)
		}
		failure = errors.New("down")
		time.Sleep(3 * time.Second)
		start := time.Now()
		if r.Ready(t.Context()) {
			t.Error("ready while the dependency is down")
		}
		if took := time.Since(start); took != time.Second {
			t.Errorf("the check took %s, want the limit of 1s", took)
		}
		failure = nil
		time.Sleep(3 * time.Second)
		if !r.Ready(t.Context()) {
			t.Error("not ready after the dependency recovered")
		}
	})
}

// collector counts the OTLP requests for each path.
func collector(t *testing.T) (url string, traces, metrics *atomic.Int32) {
	t.Helper()
	traces, metrics = new(atomic.Int32), new(atomic.Int32)
	mux := http.NewServeMux()
	mux.HandleFunc("POST /v1/traces", func(http.ResponseWriter, *http.Request) { traces.Add(1) })
	mux.HandleFunc("POST /v1/metrics", func(http.ResponseWriter, *http.Request) { metrics.Add(1) })
	server := httptest.NewServer(mux)
	t.Cleanup(server.Close)
	return server.URL, traces, metrics
}

func TestStartExportsTracesAndMetrics(t *testing.T) {
	url, traces, metrics := collector(t)
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", url)
	p, err := telemetry.Start(t.Context(), id, slog.New(slog.DiscardHandler))
	if err != nil {
		t.Fatal(err)
	}
	_, span := p.Tracer.Tracer("test").Start(t.Context(), "work")
	span.End()
	if err := p.Shutdown(t.Context()); err != nil {
		t.Fatal(err)
	}
	if traces.Load() == 0 || metrics.Load() == 0 {
		t.Errorf("the collector received %d trace and %d metric requests", traces.Load(), metrics.Load())
	}
}

func TestStartExportsNothingWithoutAnEndpoint(t *testing.T) {
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "")
	p, err := telemetry.Start(t.Context(), id, slog.New(slog.DiscardHandler))
	if err != nil {
		t.Fatal(err)
	}
	_, span := p.Tracer.Tracer("test").Start(t.Context(), "work")
	if span.SpanContext().IsSampled() {
		t.Error("a span was sampled, but nothing exports it")
	}
	span.End()
	if err := p.Shutdown(t.Context()); err != nil {
		t.Errorf("Shutdown() = %v", err)
	}
}

// Since otlptracehttp v1.48.0 the exporter retries an unreachable collector.
// The budget of the caller must still end the shutdown.
func TestShutdownWithADeadCollectorStaysInTheBudget(t *testing.T) {
	listener, err := (&net.ListenConfig{}).Listen(t.Context(), "tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := listener.Addr().String()
	if err = listener.Close(); err != nil {
		t.Fatal(err)
	}
	t.Setenv("OTEL_EXPORTER_OTLP_ENDPOINT", "http://"+address)
	p, err := telemetry.Start(t.Context(), id, slog.New(slog.DiscardHandler))
	if err != nil {
		t.Fatal(err)
	}
	_, span := p.Tracer.Tracer("test").Start(t.Context(), "work")
	span.End()

	const budget = 200 * time.Millisecond
	ctx, cancel := context.WithTimeout(t.Context(), budget)
	defer cancel()
	start := time.Now()
	if err := p.Shutdown(ctx); err == nil {
		t.Error("Shutdown() hid the failed flush")
	}
	if took := time.Since(start); took > 10*budget {
		t.Errorf("Shutdown() took %s with a budget of %s", took, budget)
	}
}
