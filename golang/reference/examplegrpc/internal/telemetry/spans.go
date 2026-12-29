package telemetry

import (
	"context"
	"strings"

	"go.opentelemetry.io/otel/attribute"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
)

// WithoutQuery removes the query string from every span. A query can hold an
// address, a search text or a token, and the instrumentation records it.
func WithoutQuery(next sdktrace.SpanExporter) sdktrace.SpanExporter { return queryFilter{next} }

type queryFilter struct{ sdktrace.SpanExporter }

func (f queryFilter) ExportSpans(ctx context.Context, spans []sdktrace.ReadOnlySpan) error {
	clean := make([]sdktrace.ReadOnlySpan, len(spans))
	for i, span := range spans {
		clean[i] = spanWithoutQuery{span}
	}
	return f.SpanExporter.ExportSpans(ctx, clean) //nolint:wrapcheck // this type is transparent
}

type spanWithoutQuery struct{ sdktrace.ReadOnlySpan }

func (s spanWithoutQuery) Attributes() []attribute.KeyValue {
	original := s.ReadOnlySpan.Attributes()
	kept := make([]attribute.KeyValue, 0, len(original))
	for _, a := range original {
		switch a.Key {
		case "url.query":
			continue
		case "url.full":
			address, _, _ := strings.Cut(a.Value.AsString(), "?")
			a = attribute.String("url.full", address)
		}
		kept = append(kept, a)
	}
	return kept
}
