// Package telemetry owns the process signals: the loggers, the OpenTelemetry
// providers and the readiness state. It implements platform/operations.md.
package telemetry

import (
	"context"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"runtime"
	"slices"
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

type fieldsKey struct{}

// WithFields returns a context whose fields every record has, for example the
// identifiers of the event in progress.
func WithFields(ctx context.Context, fields ...slog.Attr) context.Context {
	return context.WithValue(ctx, fieldsKey{}, append(slices.Clip(fieldsFrom(ctx)), fields...))
}

func fieldsFrom(ctx context.Context) []slog.Attr {
	fields, _ := ctx.Value(fieldsKey{}).([]slog.Attr) //nolint:errcheck // absent means none
	return fields
}

// contextHandler adds the fields and the identifiers from the context.
type contextHandler struct{ slog.Handler }

func (h contextHandler) Handle(ctx context.Context, r slog.Record) error {
	if id := RequestIDFrom(ctx); id != "" {
		r.AddAttrs(slog.String("request_id", id))
	}
	r.AddAttrs(fieldsFrom(ctx)...)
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

// ErrorAttrs returns the shared fields of an error record.
//
// The text of a library can quote the data of a user. The adapter that calls the
// library replaces it, see internal/db/driver_error.go. ErrorAttrs is the second
// barrier for the most likely case, a database error.
func ErrorAttrs(err error) []slog.Attr {
	text := err.Error()
	if refused, ok := errors.AsType[sqlError](err); ok {
		text = strings.ReplaceAll(text, refused.Error(), "SQLSTATE "+refused.SQLState())
	}
	return []slog.Attr{slog.String("error_type", ErrorType(err)), slog.String("error_message", text)}
}

// sqlError is an error of the PostgreSQL driver.
type sqlError interface {
	error
	SQLState() string
}

// ErrorType returns the type of the innermost error, because the outer types are
// only wrappers.
func ErrorType(err error) string {
	for next := errors.Unwrap(err); next != nil; next = errors.Unwrap(err) {
		err = next
	}
	return fmt.Sprintf("%T", err)
}

// PanicText returns the text of a panic. An error of a library can quote data, so
// only its type is safe.
func PanicText(cause any) string {
	switch cause := cause.(type) {
	case runtime.Error:
		return cause.Error()
	case string:
		return cause
	default:
		return fmt.Sprintf("panic with a %T", cause)
	}
}
