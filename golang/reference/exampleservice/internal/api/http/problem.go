package http

import (
	"context"
	"encoding/json/v2"
	"errors"
	"log/slog"
	"net/http"
	"strings"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/telemetry"
)

// statusClientClosedRequest is the status in the access log and the metric when
// the client went away. No client receives it.
const statusClientClosedRequest = 499

// problem is the RFC 9457 body of every failure. See platform/http-contract.md.
type problem struct {
	Type      string       `json:"type"`
	Title     string       `json:"title"`
	Status    int          `json:"status"`
	Detail    string       `json:"detail"`
	Code      string       `json:"code"`
	RequestID string       `json:"requestId"`
	Errors    []fieldError `json:"errors,omitzero"`
}

type fieldError struct {
	Field   string `json:"field"`
	Code    string `json:"code"`
	Message string `json:"message"`
}

// kind is a failure class with fixed text. The detail never contains the text
// of an error, because that text can hold a type name or SQL.
type kind struct {
	status     int
	code       string
	title      string
	detail     string
	retryAfter string
}

var (
	kindMalformed      = kind{status: http.StatusBadRequest, code: "malformed_request", title: "Malformed request", detail: "The request body is not valid JSON."}
	kindValidation     = kind{status: http.StatusBadRequest, code: "validation_failed", title: "Validation failed", detail: "One or more fields are invalid."}
	kindKeyInvalid     = kind{status: http.StatusBadRequest, code: "idempotency_key_invalid", title: "Idempotency key invalid", detail: "Idempotency-Key must have 1 to 128 characters from A-Z a-z 0-9 . _ : -"}
	kindUnauthorized   = kind{status: http.StatusUnauthorized, code: "unauthenticated", title: "Unauthenticated", detail: "A valid access token is required."}
	kindForbidden      = kind{status: http.StatusForbidden, code: "forbidden", title: "Forbidden", detail: "The caller does not have the required role."}
	kindNotFound       = kind{status: http.StatusNotFound, code: "not_found", title: "Not found", detail: "The resource does not exist."}
	kindMethod         = kind{status: http.StatusMethodNotAllowed, code: "method_not_allowed", title: "Method not allowed", detail: "The route does not support this method."}
	kindNameTaken      = kind{status: http.StatusConflict, code: "widget_name_taken", title: "Widget name taken", detail: "Another widget already has this name."}
	kindKeyInProgress  = kind{status: http.StatusConflict, code: "idempotency_in_progress", title: "Request in progress", detail: "A request with this idempotency key is in progress.", retryAfter: "1"}
	kindTooLarge       = kind{status: http.StatusRequestEntityTooLarge, code: "payload_too_large", title: "Payload too large", detail: "The request body is too large."}
	kindMediaType      = kind{status: http.StatusUnsupportedMediaType, code: "unsupported_media_type", title: "Unsupported media type", detail: "Send the body as application/json."}
	kindKeyReused      = kind{status: http.StatusUnprocessableEntity, code: "idempotency_key_reused", title: "Idempotency key reused", detail: "The idempotency key was used with a different request body."}
	kindClientClosed   = kind{status: statusClientClosedRequest, code: "client_closed_request", title: "Client closed request", detail: "The client closed the request."}
	kindInternal       = kind{status: http.StatusInternalServerError, code: "internal_error", title: "Internal error", detail: "The service could not complete the request."}
	kindOverloaded     = kind{status: http.StatusServiceUnavailable, code: "overloaded", title: "Overloaded", detail: "Too many requests are in progress. Try again later.", retryAfter: "1"}
	kindUnavailable    = kind{status: http.StatusServiceUnavailable, code: "dependency_unavailable", title: "Dependency unavailable", detail: "A required dependency does not answer. Try again later.", retryAfter: "1"}
	kindDeadlineExceed = kind{status: http.StatusGatewayTimeout, code: "deadline_exceeded", title: "Deadline exceeded", detail: "The service did not complete the request in time."}
)

// Transport errors that core does not know.
var (
	errMalformedBody    = errors.New("malformed request body")
	errMediaType        = errors.New("unsupported media type")
	errInvalidKey       = errors.New("invalid idempotency key")
	errRouteNotFound    = errors.New("route not found")
	errMethodNotAllowed = errors.New("method not allowed")
	errOverloaded       = errors.New("too many requests in progress")
)

// classify is the only place that turns an error into a status and a code.
func classify(ctx context.Context, err error) kind {
	// A cancelled or expired request can surface as any error of a dependency.
	switch {
	case errors.Is(ctx.Err(), context.Canceled):
		return kindClientClosed
	case errors.Is(ctx.Err(), context.DeadlineExceeded), errors.Is(err, context.DeadlineExceeded):
		return kindDeadlineExceed
	}
	if _, ok := errors.AsType[*core.ValidationError](err); ok {
		return kindValidation
	}
	if _, ok := errors.AsType[*http.MaxBytesError](err); ok {
		return kindTooLarge
	}
	for _, known := range []struct {
		err  error
		kind kind
	}{
		{errMalformedBody, kindMalformed},
		{errMediaType, kindMediaType},
		{errInvalidKey, kindKeyInvalid},
		{errRouteNotFound, kindNotFound},
		{errMethodNotAllowed, kindMethod},
		{core.ErrUnauthenticated, kindUnauthorized},
		{core.ErrForbidden, kindForbidden},
		{core.ErrNotFound, kindNotFound},
		{core.ErrNameTaken, kindNameTaken},
		{core.ErrIdempotencyInProgress, kindKeyInProgress},
		{core.ErrIdempotencyKeyReused, kindKeyReused},
		{core.ErrUnavailable, kindUnavailable},
		{errOverloaded, kindOverloaded},
	} {
		if errors.Is(err, known.err) {
			return known.kind
		}
	}
	return kindInternal
}

// fail writes the problem for err. It logs a server error once, here. The
// access record already covers a client error.
func (s *Server) fail(w http.ResponseWriter, r *http.Request, err error) {
	k := classify(r.Context(), err)
	// An overload is not an error of the code, and one record for each refusal
	// would add to it. The access log has it.
	if k.status >= http.StatusInternalServerError && k != kindOverloaded {
		s.logger.LogAttrs(r.Context(), slog.LevelError, "request failed", telemetry.ErrorAttrs(err)...)
	}
	body := problem{
		Type:      "/problems/" + strings.ReplaceAll(k.code, "_", "-"),
		Title:     k.title,
		Status:    k.status,
		Detail:    k.detail,
		Code:      k.code,
		RequestID: telemetry.RequestIDFrom(r.Context()),
	}
	if invalid, ok := errors.AsType[*core.ValidationError](err); ok {
		for _, f := range invalid.Fields {
			body.Errors = append(body.Errors, fieldError(f))
		}
	}
	if k.retryAfter != "" {
		w.Header().Set("Retry-After", k.retryAfter)
	}
	raw, err := json.Marshal(body)
	if err != nil {
		panic("http: marshal problem: " + err.Error()) // every field is a string or a number
	}
	s.write(w, r, k.status, "application/problem+json", raw)
}

// write sends a complete body.
func (s *Server) write(w http.ResponseWriter, r *http.Request, status int, contentType string, body []byte) {
	w.Header().Set("Content-Type", contentType)
	w.WriteHeader(status)
	if _, err := w.Write(body); err != nil && r.Context().Err() == nil { //nolint:gosec // the body is JSON and nosniff is set
		s.logger.LogAttrs(r.Context(), slog.LevelWarn, "response write failed", telemetry.ErrorAttrs(err)...)
	}
}
