package telemetry

import (
	"context"
	"io"
	"log/slog"
)

// AuditResult is the outcome of an audited action.
type AuditResult string

// The audit results that platform/security.md defines.
const (
	AuditSuccess AuditResult = "success"
	AuditFailure AuditResult = "failure"
	AuditDenied  AuditResult = "denied"
)

// AuditEvent says who did what to which resource. It holds identifiers only.
// Never put a token, a request body or personal data in it.
type AuditEvent struct {
	Actor    string
	Tenant   string
	Action   string
	Resource string
	Result   AuditResult
}

// AuditLogger writes audit records to the log stream with "stream": "audit".
type AuditLogger struct{ logger *slog.Logger }

// NewAuditLogger returns a logger with a fixed level. LOG_LEVEL does not affect
// it, so an operator cannot silence the audit trail by accident.
func NewAuditLogger(w io.Writer, id Identity) *AuditLogger {
	return &AuditLogger{slog.New(newHandler(w, id, slog.LevelInfo)).With("stream", "audit")}
}

// Emit writes one record. The context supplies the request ID and the source.
// A failed authentication has no actor, so the source is the only lead.
func (a *AuditLogger) Emit(ctx context.Context, e AuditEvent) {
	a.logger.LogAttrs(ctx, slog.LevelInfo, "audit event",
		slog.String("source", sourceFrom(ctx)),
		slog.String("actor", e.Actor),
		slog.String("tenant", e.Tenant),
		slog.String("action", e.Action),
		slog.String("resource", e.Resource),
		slog.String("result", string(e.Result)),
	)
}
