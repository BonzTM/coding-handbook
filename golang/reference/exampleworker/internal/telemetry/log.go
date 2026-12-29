// Package telemetry owns the process signals: the loggers, the OpenTelemetry
// providers and the readiness state. It implements platform/operations.md.
package telemetry

import (
	"context"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"strings"

	"go.opentelemetry.io/otel/trace"
)

// Identity names the process in every log record, span and metric.
type Identity struct {
	Service     string
	Version     string
	Environment string
}

// NewLogger returns the application logger. It writes one JSON object per line.
func NewLogger(w io.Writer, id Identity, level slog.Leveler) *slog.Logger {
	return slog.New(newHandler(w, id, level))
}

func newHandler(w io.Writer, id Identity, level slog.Leveler) slog.Handler {
	h := slog.NewJSONHandler(w, &slog.HandlerOptions{Level: level, ReplaceAttr: platformNames})
	return contextHandler{h.WithAttrs([]slog.Attr{
		slog.String("service", id.Service),
		slog.String("version", id.Version),
		slog.String("environment", id.Environment),
	})}
}

// platformNames renames the built-in slog fields to the shared log schema.
func platformNames(groups []string, a slog.Attr) slog.Attr {
	if len(groups) > 0 {
		return a
	}
	switch a.Key {
	case slog.TimeKey:
		return slog.Time("timestamp", a.Value.Time().UTC())
	case slog.LevelKey:
		return slog.String(slog.LevelKey, strings.ToLower(a.Value.String()))
	case slog.MessageKey:
		return slog.Attr{Key: "message", Value: a.Value}
	default:
		return a
	}
}

type requestIDKey struct{}

// WithRequestID stores the request ID. Every record that is logged with the
// returned context then carries it.
func WithRequestID(ctx context.Context, id string) context.Context {
	return context.WithValue(ctx, requestIDKey{}, id)
}

// RequestIDFrom returns the request ID, or "" outside a request.
func RequestIDFrom(ctx context.Context) string {
	id, _ := ctx.Value(requestIDKey{}).(string) //nolint:errcheck // an absent ID is the empty string
	return id
}

// contextHandler adds the request and trace identifiers from the context.
type contextHandler struct{ slog.Handler }

func (h contextHandler) Handle(ctx context.Context, r slog.Record) error {
	if id := RequestIDFrom(ctx); id != "" {
		r.AddAttrs(slog.String("request_id", id))
	}
	if span := trace.SpanContextFromContext(ctx); span.IsValid() {
		r.AddAttrs(
			slog.String("trace_id", span.TraceID().String()),
			slog.String("span_id", span.SpanID().String()),
		)
	}
	return h.Handler.Handle(ctx, r) //nolint:wrapcheck // a handler wrapper returns the error of its delegate
}

func (h contextHandler) WithAttrs(attrs []slog.Attr) slog.Handler {
	return contextHandler{h.Handler.WithAttrs(attrs)}
}

func (h contextHandler) WithGroup(name string) slog.Handler {
	return contextHandler{h.Handler.WithGroup(name)}
}

// ErrorAttrs returns the shared fields of an error record. The type is that of
// the innermost error, because the outer types are only wrappers.
func ErrorAttrs(err error) []slog.Attr {
	cause := err
	for next := errors.Unwrap(cause); next != nil; next = errors.Unwrap(cause) {
		cause = next
	}
	return []slog.Attr{
		slog.String("error_type", fmt.Sprintf("%T", cause)),
		slog.String("error_message", err.Error()),
	}
}
