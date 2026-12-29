package http_test

import (
	"context"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"net/netip"
	"strings"
	"testing"
	"time"
	"uuid"

	"github.com/getkin/kin-openapi/openapi3"
	"github.com/getkin/kin-openapi/openapi3filter"
	"github.com/getkin/kin-openapi/routers"
	"github.com/getkin/kin-openapi/routers/gorillamux"
	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/metric/metricdata"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"

	httpapi "github.com/example/exampleservice/internal/api/http"
	"github.com/example/exampleservice/internal/config"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db"
	"github.com/example/exampleservice/internal/telemetry"
	"github.com/example/exampleservice/internal/testutil"
)

const (
	maxBody        = 1024
	maxConcurrent  = 3
	requestTimeout = 10 * time.Second
)

// callers maps a token to a caller. auth tests the real verifier.
type callers map[string]core.Principal

func (c callers) Verify(_ context.Context, raw string) (core.Principal, error) {
	if raw == "keys-not-loaded" {
		return core.Principal{}, core.ErrUnavailable
	}
	if p, ok := c[raw]; ok {
		return p, nil
	}
	return core.Principal{}, core.ErrUnauthenticated
}

var knownCallers = callers{
	"writer":       {Subject: "user-1", TenantID: "tenant-1", Roles: []core.Role{core.RoleReader, core.RoleWriter}},
	"other-writer": {Subject: "user-2", TenantID: "tenant-1", Roles: []core.Role{core.RoleReader, core.RoleWriter}},
	"reader":       {Subject: "user-3", TenantID: "tenant-1", Roles: []core.Role{core.RoleReader}},
	"other-tenant": {Subject: "user-4", TenantID: "tenant-2", Roles: []core.Role{core.RoleReader, core.RoleWriter}},
}

type harness struct {
	handler http.Handler
	server  *http.Server
	logs    *testutil.Lines
	metrics *sdkmetric.ManualReader
	ready   *telemetry.Readiness
	router  routers.Router
}

// newHarness builds the real server on the memory store. change replaces parts.
func newHarness(t *testing.T, level slog.Level, change func(*httpapi.Deps)) *harness {
	t.Helper()
	id := telemetry.Identity{Service: "exampleservice", Version: "v1.2.3", Environment: "test"}
	h := &harness{logs: &testutil.Lines{}, metrics: sdkmetric.NewManualReader(), ready: telemetry.NewReadiness(), router: loadContract(t)}
	clock := testutil.NewClock()
	store := db.NewMemory(clock.Now)
	deps := httpapi.Deps{
		Widgets:   core.NewService(store, clock.Now, func() string { return uuid.NewV7().String() }),
		Writes:    store,
		Verifier:  knownCallers,
		Readiness: h.ready,
		Logger:    telemetry.NewLogger(h.logs, id, level),
		Audit:     telemetry.NewAuditLogger(h.logs, id),
		Tracer:    sdktrace.NewTracerProvider(),
		Meter:     sdkmetric.NewMeterProvider(sdkmetric.WithReader(h.metrics)),
	}
	if change != nil {
		change(&deps)
	}
	server, err := httpapi.New(config.HTTPConfig{
		Host: "127.0.0.1", RequestTimeout: requestTimeout, MaxBodyBytes: maxBody, MaxConcurrentRequests: maxConcurrent,
		TrustedProxies: []netip.Prefix{netip.MustParsePrefix("192.0.2.0/24")}, // the peer of httptest
	}, deps)
	if err != nil {
		t.Fatal(err)
	}
	h.server, h.handler = server, server.Handler
	return h
}

func loadContract(t *testing.T) routers.Router {
	t.Helper()
	doc, err := openapi3.NewLoader().LoadFromFile("../../../api/openapi.yaml")
	if err != nil {
		t.Fatal(err)
	}
	if err = doc.Validate(t.Context()); err != nil {
		t.Fatal(err)
	}
	doc.Servers = nil // match any host
	router, err := gorillamux.NewRouter(doc)
	if err != nil {
		t.Fatal(err)
	}
	return router
}

type request struct {
	method, path, body string
	token              string
	key                string
	header             map[string]string
}

func (r request) build(ctx context.Context) *http.Request {
	req := httptest.NewRequestWithContext(ctx, r.method, r.path, strings.NewReader(r.body))
	if r.token != "" {
		req.Header.Set("Authorization", "Bearer "+r.token)
	}
	if r.key != "" {
		req.Header.Set("Idempotency-Key", r.key)
	}
	if r.body != "" {
		req.Header.Set("Content-Type", "application/json")
	}
	for name, value := range r.header {
		req.Header.Set(name, value)
	}
	return req
}

func create(token, key, name string) request {
	return request{method: http.MethodPost, path: "/widgets", token: token, key: key, body: `{"name":"` + name + `"}`}
}

// send returns the response. It also checks the response against the OpenAPI
// document when the document has the route, so every test covers the contract.
func (h *harness) send(t *testing.T, r request) *httptest.ResponseRecorder {
	t.Helper()
	return h.sendContext(t, t.Context(), r)
}

func (h *harness) sendContext(t *testing.T, ctx context.Context, r request) *httptest.ResponseRecorder { //nolint:revive // t is first in a helper
	t.Helper()
	req := r.build(ctx)
	w := httptest.NewRecorder()
	h.handler.ServeHTTP(w, req)
	h.checkContract(t, req, w)
	return w
}

func (h *harness) checkContract(t *testing.T, req *http.Request, w *httptest.ResponseRecorder) {
	t.Helper()
	route, params, err := h.router.FindRoute(req)
	if err != nil {
		return
	}
	input := &openapi3filter.ResponseValidationInput{
		RequestValidationInput: &openapi3filter.RequestValidationInput{Request: req, PathParams: params, Route: route},
		Status:                 w.Code,
		Header:                 w.Header(),
		Body:                   io.NopCloser(strings.NewReader(w.Body.String())),
	}
	if err := openapi3filter.ValidateResponse(context.WithoutCancel(req.Context()), input); err != nil {
		t.Errorf("%s %s: the response does not match api/openapi.yaml: %v", req.Method, req.URL, err)
	}
}

// requestCount returns the number of requests in http.server.request.duration
// with the status.
func (h *harness) requestCount(t *testing.T, status int) uint64 {
	t.Helper()
	var total uint64
	for _, point := range h.histogram(t, "http.server.request.duration") {
		if got, _ := point.Attributes.Value("http.response.status_code"); got.AsInt64() == int64(status) {
			total += point.Count
		}
	}
	return total
}

func (h *harness) histogram(t *testing.T, name string) []metricdata.HistogramDataPoint[float64] {
	t.Helper()
	var data metricdata.ResourceMetrics
	if err := h.metrics.Collect(t.Context(), &data); err != nil {
		t.Fatal(err)
	}
	for _, scope := range data.ScopeMetrics {
		for _, m := range scope.Metrics {
			if m.Name == name {
				return m.Data.(metricdata.Histogram[float64]).DataPoints //nolint:errcheck,forcetypeassert // the instrument is a histogram
			}
		}
	}
	return nil
}
