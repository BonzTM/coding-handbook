package telemetry

import (
	"context"
	"slices"
	"strings"

	"go.opentelemetry.io/otel/attribute"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
)

// WithoutData removes from every span what can hold the data of a user: the query
// string, the text of an error and the description of the status. An
// instrumentation library records them by itself. A span keeps the type of the
// error. The log record with the same trace ID has the safe text.
func WithoutData(next sdktrace.SpanExporter) sdktrace.SpanExporter { return dataFilter{next} }

type dataFilter struct{ sdktrace.SpanExporter }

func (f dataFilter) ExportSpans(ctx context.Context, spans []sdktrace.ReadOnlySpan) error {
	clean := make([]sdktrace.ReadOnlySpan, len(spans))
	for i, span := range spans {
		clean[i] = spanWithoutData{span}
	}
	return f.SpanExporter.ExportSpans(ctx, clean) //nolint:wrapcheck // this type is transparent
}

type spanWithoutData struct{ sdktrace.ReadOnlySpan }

func (s spanWithoutData) Attributes() []attribute.KeyValue { return safe(s.ReadOnlySpan.Attributes()) }

func (s spanWithoutData) Status() sdktrace.Status {
	return sdktrace.Status{Code: s.ReadOnlySpan.Status().Code}
}

func (s spanWithoutData) Events() []sdktrace.Event {
	events := slices.Clone(s.ReadOnlySpan.Events())
	for i := range events {
		events[i].Attributes = safe(events[i].Attributes)
	}
	return events
}

func safe(attributes []attribute.KeyValue) []attribute.KeyValue {
	kept := make([]attribute.KeyValue, 0, len(attributes))
	for _, a := range attributes {
		switch a.Key {
		case "url.query", "exception.message", "exception.stacktrace", "db.query.text":
			continue
		case "url.full":
			address, _, _ := strings.Cut(a.Value.AsString(), "?")
			a = attribute.String("url.full", address)
		}
		kept = append(kept, a)
	}
	return kept
}
