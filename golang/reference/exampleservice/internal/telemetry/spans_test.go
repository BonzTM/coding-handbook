package telemetry_test

import (
	"errors"
	"fmt"
	"strings"
	"testing"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/codes"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/sdk/trace/tracetest"

	"github.com/example/exampleservice/internal/telemetry"
)

// The span has everything that an instrumentation library writes by itself.
func TestSpansHaveNoData(t *testing.T) {
	const data = "ada@example.com"
	exported := tracetest.NewInMemoryExporter()
	provider := sdktrace.NewTracerProvider(sdktrace.WithSyncer(telemetry.WithoutData(exported)))
	_, span := provider.Tracer("test").Start(t.Context(), "call")
	span.SetAttributes(
		attribute.String("url.path", "/widgets"), attribute.String("url.query", "email="+data),
		attribute.String("url.full", "https://api.example.com/users?email="+data),
		attribute.String("db.query.text", "SELECT '"+data+"'"),
	)
	err := errors.New("duplicate key " + data)
	span.RecordError(err)
	span.SetStatus(codes.Error, err.Error())
	span.End()

	got := exported.GetSpans()[0]
	if text := fmt.Sprintf("%+v", got); strings.Contains(text, data) {
		t.Errorf("the span has the data: %s", text)
	}
	if len(got.Attributes) != 2 || got.Status.Code != codes.Error || len(got.Events) != 1 || got.Events[0].Attributes[0].Key != "exception.type" {
		t.Errorf("the span lost more than the data: %+v", got)
	}
}
