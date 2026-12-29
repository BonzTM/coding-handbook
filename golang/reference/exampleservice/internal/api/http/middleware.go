package http

import (
	"context"
	"errors"
	"log/slog"
	"net/http"
	"regexp"
	"runtime/debug"
	"slices"
	"strings"
	"time"
	"uuid"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/telemetry"
)

type middleware func(http.Handler) http.Handler

// chain wraps h. The first middleware is the outermost.
func chain(h http.Handler, layers ...middleware) http.Handler {
	for _, layer := range slices.Backward(layers) {
		h = layer(h)
	}
	return h
}

var validRequestID = regexp.MustCompile(`^[A-Za-z0-9._-]{1,64}$`)

// requestID accepts a safe inbound ID or creates one, and returns it.
func requestID(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		id := r.Header.Get("X-Request-Id")
		if !validRequestID.MatchString(id) {
			id = uuid.NewV7().String()
		}
		w.Header().Set("X-Request-Id", id)
		next.ServeHTTP(w, r.WithContext(telemetry.WithRequestID(r.Context(), id)))
	})
}

// securityHeaders covers every response, because net/http keeps headers that
// are set before a handler fails.
func securityHeaders(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("X-Content-Type-Options", "nosniff")
		w.Header().Set("Referrer-Policy", "no-referrer")
		w.Header().Set("Cache-Control", "no-store")
		next.ServeHTTP(w, r)
	})
}

// source puts the client address in the context for the audit trail.
func (s *Server) source(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		address := telemetry.ClientAddress(r.RemoteAddr, r.Header.Values("X-Forwarded-For"), s.cfg.TrustedProxies)
		next.ServeHTTP(w, r.WithContext(telemetry.WithSource(r.Context(), address)))
	})
}

// recorder remembers the status. Unwrap keeps http.ResponseController working.
type recorder struct {
	http.ResponseWriter
	status int
}

func (r *recorder) WriteHeader(status int) {
	if r.status == 0 {
		r.status = status
	}
	r.ResponseWriter.WriteHeader(status)
}

func (r *recorder) Write(b []byte) (int, error) {
	if r.status == 0 {
		r.status = http.StatusOK
	}
	return r.ResponseWriter.Write(b) //nolint:wrapcheck // a writer wrapper returns the error of its delegate
}

func (r *recorder) Unwrap() http.ResponseWriter { return r.ResponseWriter }

type routeKey struct{}

// captureRoute stores the matched route template for the access log. Outer
// layers cannot read r.Pattern, because inner layers copy the request.
func captureRoute(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		defer func() {
			if route, ok := r.Context().Value(routeKey{}).(*string); ok {
				_, *route, _ = strings.Cut(r.Pattern, " ")
			}
		}()
		next.ServeHTTP(w, r)
	})
}

// accessLog writes one record for each request, whatever layer answered it.
func (s *Server) accessLog(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		var route string
		rec := &recorder{ResponseWriter: w}
		next.ServeHTTP(rec, r.WithContext(context.WithValue(r.Context(), routeKey{}, &route)))
		s.logger.LogAttrs(r.Context(), slog.LevelInfo, "request completed",
			slog.String("http_method", r.Method),
			slog.String("http_route", route),
			slog.Int("http_status", rec.status),
			slog.Float64("duration_ms", float64(time.Since(start).Microseconds())/1000),
		)
	})
}

// recovery turns a panic into a 500 problem. If the response already started,
// it aborts the connection, so the client sees a broken response and not a
// complete one.
func (s *Server) recovery(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		rec := &recorder{ResponseWriter: w}
		defer func() {
			cause := recover()
			if cause == nil {
				return
			}
			if err, ok := cause.(error); ok && errors.Is(err, http.ErrAbortHandler) {
				panic(cause)
			}
			s.logger.LogAttrs(r.Context(), slog.LevelError, "handler panicked",
				slog.String("error_type", "panic"),
				slog.String("error_message", telemetry.PanicText(cause)),
				slog.String("error_stack", string(debug.Stack())),
			)
			if rec.status != 0 {
				panic(http.ErrAbortHandler)
			}
			s.fail(rec, r, errors.New("handler panicked"))
		}()
		next.ServeHTTP(rec, r)
	})
}

// concurrency refuses a request when too many are in progress. A queue would
// make every request late.
func (s *Server) concurrency(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		select {
		case s.slots <- struct{}{}:
			defer func() { <-s.slots }()
			next.ServeHTTP(w, r)
		default:
			s.fail(w, r, errOverloaded)
		}
	})
}

// limits applies the body limit and the deadline of the request. The body limit
// counts what a layer reads, so a request without a valid token costs nothing.
func (s *Server) limits(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		r.Body = http.MaxBytesReader(w, r.Body, s.cfg.MaxBodyBytes)
		ctx, cancel := context.WithTimeout(r.Context(), s.cfg.RequestTimeout)
		defer cancel()
		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

// authenticate puts the caller in the context or answers 401.
func (s *Server) authenticate(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		caller, err := s.caller(r)
		if errors.Is(err, core.ErrUnavailable) {
			s.fail(w, r, err)
			return
		}
		if err != nil {
			s.logger.LogAttrs(r.Context(), slog.LevelInfo, "authentication failed", telemetry.ErrorAttrs(err)...)
			s.audit.Emit(r.Context(), telemetry.AuditEvent{Action: "authenticate", Result: telemetry.AuditFailure})
			w.Header().Set("WWW-Authenticate", "Bearer")
			s.fail(w, r, core.ErrUnauthenticated)
			return
		}
		next.ServeHTTP(w, r.WithContext(core.WithPrincipal(r.Context(), caller)))
	})
}

func (s *Server) caller(r *http.Request) (core.Principal, error) {
	if s.verifier == nil {
		return developmentCaller, nil
	}
	scheme, token, _ := strings.Cut(r.Header.Get("Authorization"), " ")
	if !strings.EqualFold(scheme, "Bearer") || token == "" {
		return core.Principal{}, errors.New("no bearer token")
	}
	return s.verifier.Verify(r.Context(), token)
}

// developmentCaller exists only while authentication is off. Config allows that
// only in development and test.
var developmentCaller = core.Principal{
	Subject:  "local-development",
	TenantID: "local-development",
	Roles:    []core.Role{core.RoleReader, core.RoleWriter},
}

// authorize checks the role before the handler runs. The use case checks it
// again. The early check protects the stored response of an idempotent write.
func (s *Server) authorize(role core.Role) middleware {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			if _, err := core.Authorize(r.Context(), role); err != nil {
				caller, _ := core.PrincipalFrom(r.Context())
				s.audit.Emit(r.Context(), telemetry.AuditEvent{
					Actor:    caller.Subject,
					Tenant:   caller.TenantID,
					Action:   "authorize",
					Resource: r.Pattern,
					Result:   telemetry.AuditDenied,
				})
				s.fail(w, r, err)
				return
			}
			next.ServeHTTP(w, r)
		})
	}
}
