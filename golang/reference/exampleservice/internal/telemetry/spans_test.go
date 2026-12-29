package telemetry_test

import (
	"testing"

	"go.opentelemetry.io/otel/attribute"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"go.opentelemetry.io/otel/sdk/trace/tracetest"

	"github.com/example/exampleservice/internal/telemetry"
)

func TestSpansHaveNoQueryString(t *testing.T) {
	exported := tracetest.NewInMemoryExporter()
	provider := sdktrace.NewTracerProvider(sdktrace.WithSyncer(telemetry.WithoutQuery(exported)))
	_, span := provider.Tracer("test").Start(t.Context(), "call")
	span.SetAttributes(
		attribute.String("url.path", "/widgets"), attribute.String("url.query", "email=a@example.com"),
		attribute.String("url.full", "https://api.example.com/users?email=a@example.com"),
	)
	span.End()
	got := map[string]string{}
	for _, a := range exported.GetSpans()[0].Attributes {
		got[string(a.Key)] = a.Value.AsString()
	}
	if len(got) != 2 || got["url.path"] != "/widgets" || got["url.full"] != "https://api.example.com/users" {
		t.Errorf("attributes = %v", got)
	}
}
