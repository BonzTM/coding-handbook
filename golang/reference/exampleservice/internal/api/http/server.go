// Package http is the HTTP adapter. It decodes a request, calls one use case
// and encodes the result. The shapes come from platform/http-contract.md and
// api/openapi.yaml.
package http

import (
	"context"
	"fmt"
	"log/slog"
	"net/http"
	"time"

	"go.opentelemetry.io/contrib/instrumentation/net/http/otelhttp"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/trace"

	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/telemetry"
)

const (
	readHeaderTimeout = 5 * time.Second
	// idleTimeout is longer than the one of the proxy in front. A shorter one
	// closes a connection that the proxy is about to use.
	idleTimeout = 120 * time.Second
	// writeMargin lets the handler send its own 504 before net/http closes the
	// connection.
	writeMargin = 5 * time.Second
)

type widgetService interface {
	CreateWidget(ctx context.Context, tx core.Writer, name string) (core.Widget, error)
	GetWidget(ctx context.Context, id string) (core.Widget, error)
	ListWidgets(ctx context.Context, after *core.Cursor, size int) (core.Page, error)
}

type tokenVerifier interface {
	Verify(ctx context.Context, raw string) (core.Principal, error)
}

// Deps are the collaborators of the server.
type Deps struct {
	Widgets widgetService
	Writes  core.IdempotentWrites
	// Verifier is nil only when authentication is off.
	Verifier  tokenVerifier
	Readiness *telemetry.Readiness
	Logger    *slog.Logger
	Audit     *telemetry.AuditLogger
	Tracer    trace.TracerProvider
	Meter     metric.MeterProvider
}

// Server holds the handlers.
type Server struct {
	cfg            config.HTTPConfig
	widgets        widgetService
	writes         core.IdempotentWrites
	verifier       tokenVerifier
	readiness      *telemetry.Readiness
	logger         *slog.Logger
	audit          *telemetry.AuditLogger
	tracer         trace.TracerProvider
	meter          metric.MeterProvider
	widgetsCreated metric.Int64Counter
	slots          chan struct{} // one for each request in progress
}

// New returns the http.Server of the service.
func New(cfg config.HTTPConfig, d Deps) (*http.Server, error) {
	created, err := d.Meter.Meter("github.com/example/exampleservice").Int64Counter("widgets.widget.created",
		metric.WithUnit("{widget}"), metric.WithDescription("Widgets that a client created."))
	if err != nil {
		return nil, fmt.Errorf("register metrics: %w", err)
	}
	s := &Server{
		cfg: cfg, widgets: d.Widgets, writes: d.Writes, verifier: d.Verifier, readiness: d.Readiness,
		logger: d.Logger, audit: d.Audit, tracer: d.Tracer, meter: d.Meter, widgetsCreated: created,
		slots: make(chan struct{}, cfg.MaxConcurrentRequests),
	}
	return &http.Server{
		Addr:              cfg.Addr(),
		Handler:           s.handler(),
		ReadHeaderTimeout: readHeaderTimeout,
		ReadTimeout:       cfg.RequestTimeout,
		WriteTimeout:      cfg.RequestTimeout + writeMargin,
		IdleTimeout:       idleTimeout,
		ErrorLog:          slog.NewLogLogger(d.Logger.Handler(), slog.LevelWarn),
	}, nil
}

// handler keeps the probes outside the chain, so they need no token and create
// no access record, span or metric.
func (s *Server) handler() http.Handler {
	root := http.NewServeMux()
	root.HandleFunc("GET /livez", func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(http.StatusOK) })
	root.HandleFunc("GET /readyz", s.readyz)
	root.Handle("/", chain(s.routes(),
		requestID,
		securityHeaders,
		s.source,
		s.instrument,
		s.accessLog,
		s.recovery,
		s.concurrency,
		s.limits,
		s.authenticate,
		captureRoute,
		otelhttp.RouteMiddleware,
	))
	return root
}

func (s *Server) routes() http.Handler {
	mux := http.NewServeMux()
	mux.Handle("GET /widgets", chain(http.HandlerFunc(s.listWidgets), s.authorize(core.RoleReader)))
	mux.Handle("GET /widgets/{id}", chain(http.HandlerFunc(s.getWidget), s.authorize(core.RoleReader)))
	mux.Handle("POST /widgets", chain(s.idempotent("widgets.create", s.createWidget), s.authorize(core.RoleWriter)))
	return s.withProblems(mux)
}

// withProblems replaces the plain-text 404 and 405 of the mux.
func (s *Server) withProblems(mux *http.ServeMux) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		handler, pattern := mux.Handler(r)
		if pattern != "" {
			mux.ServeHTTP(w, r)
			return
		}
		probe := &headerRecorder{header: http.Header{}}
		handler.ServeHTTP(probe, r)
		if probe.status == http.StatusMethodNotAllowed {
			w.Header().Set("Allow", probe.header.Get("Allow"))
			s.fail(w, r, errMethodNotAllowed)
			return
		}
		s.fail(w, r, errRouteNotFound)
	})
}

// headerRecorder reads the status and headers of a handler and drops its body.
type headerRecorder struct {
	header http.Header
	status int
}

func (h *headerRecorder) Header() http.Header         { return h.header }
func (h *headerRecorder) WriteHeader(status int)      { h.status = status }
func (h *headerRecorder) Write(b []byte) (int, error) { return len(b), nil }

// instrument creates the server span and http.server.request.duration.
func (s *Server) instrument(next http.Handler) http.Handler {
	return otelhttp.NewHandler(next, "http.server",
		otelhttp.WithRouteTracking(),
		otelhttp.WithTracerProvider(s.tracer),
		otelhttp.WithMeterProvider(s.meter),
	)
}

func (s *Server) readyz(w http.ResponseWriter, r *http.Request) {
	if !s.readiness.Ready(r.Context()) {
		w.WriteHeader(http.StatusServiceUnavailable)
		return
	}
	w.WriteHeader(http.StatusOK)
}
