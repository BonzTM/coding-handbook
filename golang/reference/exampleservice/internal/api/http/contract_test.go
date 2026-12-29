package http_test

import (
	"context"
	"encoding/json/v2"
	"errors"
	"fmt"
	"log/slog"
	"net/http"
	"strings"
	"sync"
	"testing"
	"testing/synctest"
	"time"

	httpapi "github.com/example/exampleservice/internal/api/http"
	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/testutil"
)

const validID = "0197a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"

type problemBody struct {
	Type      string
	Status    int
	Code      string
	RequestID string `json:"requestId"`
	Errors    []struct{ Field, Code, Message string }
}

func parse[T any](t *testing.T, raw []byte) T {
	t.Helper()
	var v T
	if err := json.Unmarshal(raw, &v, json.MatchCaseInsensitiveNames(true)); err != nil {
		t.Fatalf("%v: %s", err, raw)
	}
	return v
}

// brokenService fails or blocks in the way that a test needs.
type brokenService struct{ get func(context.Context) error }

func (brokenService) CreateWidget(context.Context, core.Writer, string) (core.Widget, error) {
	return core.Widget{}, errors.New("not used")
}

func (b brokenService) GetWidget(ctx context.Context, _ string) (core.Widget, error) {
	return core.Widget{}, b.get(ctx)
}

func (brokenService) ListWidgets(context.Context, *core.Cursor, int) (core.Page, error) {
	return core.Page{}, errors.New("not used")
}

const someID = "/widgets/0197a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"

// Every failure, in every layer, has the shared body, the request ID, the
// security headers, an access record and a metric.
func TestFailures(t *testing.T) {
	long := strings.Repeat("n", 129)
	for name, tc := range map[string]struct {
		request request
		get     func(context.Context) error
		status  int
		code    string
		field   string // "name:required" for a validation failure
	}{
		"unmatched route":      {request: request{method: "GET", path: "/nope", token: "reader"}, status: 404, code: "not_found"},
		"wrong method":         {request: request{method: "DELETE", path: "/widgets", token: "reader"}, status: 405, code: "method_not_allowed"},
		"no token":             {request: request{method: "GET", path: "/widgets"}, status: 401, code: "unauthenticated"},
		"bad token":            {request: request{method: "GET", path: "/widgets", token: "forged"}, status: 401, code: "unauthenticated"},
		"keys not loaded":      {request: request{method: "GET", path: "/widgets", token: "keys-not-loaded"}, status: 503, code: "dependency_unavailable"},
		"missing role":         {request: create("reader", "k", "n"), status: 403, code: "forbidden"},
		"absent widget":        {request: request{method: "GET", path: someID, token: "reader"}, status: 404, code: "not_found"},
		"ID in another form":   {request: request{method: "GET", path: "/widgets/1", token: "reader"}, status: 404, code: "not_found"},
		"page size of zero":    {request: request{method: "GET", path: "/widgets?pageSize=0", token: "reader"}, status: 400, code: "validation_failed", field: "pageSize:out_of_range"},
		"page size is text":    {request: request{method: "GET", path: "/widgets?pageSize=ten", token: "reader"}, status: 400, code: "validation_failed", field: "pageSize:invalid_type"},
		"bad cursor":           {request: request{method: "GET", path: "/widgets?cursor=x", token: "reader"}, status: 400, code: "validation_failed", field: "cursor:invalid_format"},
		"no idempotency key":   {request: create("writer", "", "n"), status: 400, code: "idempotency_key_invalid"},
		"long idempotency key": {request: create("writer", strings.Repeat("k", 129), "n"), status: 400, code: "idempotency_key_invalid"},
		"malformed JSON":       {request: post(`{"name":`), status: 400, code: "malformed_request"},
		"duplicate member":     {request: post(`{"name":"a","name":"b"}`), status: 400, code: "malformed_request"},
		"unknown member":       {request: post(`{"name":"a","colour":"red"}`), status: 400, code: "validation_failed", field: "colour:unknown_field"},
		"other letter case":    {request: post(`{"Name":"a"}`), status: 400, code: "validation_failed", field: "Name:unknown_field"},
		"wrong type":           {request: post(`{"name":7}`), status: 400, code: "validation_failed", field: "name:invalid_type"},
		"missing member":       {request: post(`{}`), status: 400, code: "validation_failed", field: "name:required"},
		"long name":            {request: post(`{"name":"` + long + `"}`), status: 400, code: "validation_failed", field: "name:too_long"},
		"large body":           {request: post(`{"name":"` + strings.Repeat("n", maxBody) + `"}`), status: 413, code: "payload_too_large"},
		"form body":            {request: request{method: "POST", path: "/widgets", token: "writer", key: "k", body: "name=n", header: map[string]string{"Content-Type": "application/x-www-form-urlencoded"}}, status: 415, code: "unsupported_media_type"},
		"unexpected error":     {request: request{method: "GET", path: someID, token: "reader"}, get: func(context.Context) error { return errors.New("SELECT secret") }, status: 500, code: "internal_error"},
		"panic":                {request: request{method: "GET", path: someID, token: "reader"}, get: func(context.Context) error { panic("SELECT secret") }, status: 500, code: "internal_error"},
		"database down":        {request: request{method: "GET", path: someID, token: "reader"}, get: func(context.Context) error { return fmt.Errorf("get: %w", core.ErrUnavailable) }, status: 503, code: "dependency_unavailable"},
	} {
		t.Run(name, func(t *testing.T) {
			h := newHarness(t, slog.LevelInfo, func(d *httpapi.Deps) {
				if tc.get != nil {
					d.Widgets = brokenService{tc.get}
				}
			})
			w := h.send(t, tc.request)

			if w.Code != tc.status {
				t.Fatalf("status = %d, want %d: %s", w.Code, tc.status, w.Body)
			}
			if got := w.Header().Get("Content-Type"); got != "application/problem+json" {
				t.Errorf("Content-Type = %q", got)
			}
			fixture := "problem.json"
			if tc.field != "" {
				fixture = "problem-validation.json"
			}
			testutil.SameShape(t, w.Body.Bytes(), fixture)
			body := parse[problemBody](t, w.Body.Bytes())
			if body.Code != tc.code || body.Status != tc.status || body.Type != "/problems/"+strings.ReplaceAll(tc.code, "_", "-") {
				t.Errorf("problem = %+v, want code %s", body, tc.code)
			}
			if tc.field != "" && body.Errors[0].Field+":"+body.Errors[0].Code != tc.field {
				t.Errorf("errors = %+v, want %s", body.Errors, tc.field)
			}
			if strings.Contains(w.Body.String(), "SELECT") || strings.Contains(w.Body.String(), "createWidgetRequest") {
				t.Errorf("the body shows an internal detail: %s", w.Body)
			}
			checkCommonHeaders(t, w.Header(), body.RequestID)
			if got := h.requestCount(t, tc.status); got != 1 {
				t.Errorf("http.server.request.duration counted %d requests with status %d", got, tc.status)
			}
			if got := h.logs.Find(t, "request completed"); len(got) != 1 || got[0]["http_status"] != float64(tc.status) {
				t.Errorf("access records = %v", got)
			}
		})
	}
}

func post(body string) request {
	return request{method: http.MethodPost, path: "/widgets", token: "writer", key: "k", body: body}
}

func checkCommonHeaders(t *testing.T, header http.Header, requestID string) {
	t.Helper()
	if got := header.Get("X-Request-Id"); got == "" || got != requestID {
		t.Errorf("X-Request-Id = %q, body has %q", got, requestID)
	}
	for name, want := range map[string]string{
		"X-Content-Type-Options": "nosniff", "Referrer-Policy": "no-referrer", "Cache-Control": "no-store",
	} {
		if got := header.Get(name); got != want {
			t.Errorf("%s = %q, want %q", name, got, want)
		}
	}
}

func TestMethodNotAllowedNamesTheMethods(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	w := h.send(t, request{method: "DELETE", path: "/widgets", token: "reader"})
	if got := w.Header().Get("Allow"); got != "GET, HEAD, POST" {
		t.Errorf("Allow = %q", got)
	}
}

// A handler that waits for a dependency ends at the request deadline.
func TestDeadline(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		h := newHarness(t, slog.LevelInfo, func(d *httpapi.Deps) {
			d.Widgets = brokenService{func(ctx context.Context) error {
				<-ctx.Done()
				return errors.New("the driver hides the reason")
			}}
		})
		start := time.Now()
		w := h.send(t, request{method: "GET", path: someID, token: "reader"})
		if took := time.Since(start); w.Code != http.StatusGatewayTimeout || took != requestTimeout {
			t.Errorf("status %d after %s, want 504 after %s", w.Code, took, requestTimeout)
		}
	})
}

func TestList(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	empty := h.send(t, request{method: "GET", path: "/widgets", token: "reader"})
	if got := empty.Body.String(); got != `{"items":[],"nextCursor":null}` {
		t.Errorf("empty page = %s", got)
	}
	for _, name := range []string{"a", "b", "c"} {
		if w := h.send(t, create("writer", name, name)); w.Code != http.StatusCreated {
			t.Fatalf("create %s: %s", name, w.Body)
		}
	}
	h.send(t, create("other-tenant", "x", "x"))

	type page struct {
		Items      []struct{ ID, Name string }
		NextCursor *string
	}
	first := parse[page](t, h.send(t, request{method: "GET", path: "/widgets?pageSize=2", token: "reader"}).Body.Bytes())
	if len(first.Items) != 2 || first.NextCursor == nil {
		t.Fatalf("first page = %+v", first)
	}
	last := h.send(t, request{method: "GET", path: "/widgets?pageSize=2&cursor=" + *first.NextCursor, token: "reader"})
	testutil.SameShape(t, last.Body.Bytes(), "page.json", "items")
	if got := parse[page](t, last.Body.Bytes()); len(got.Items) != 1 || got.Items[0].ID == first.Items[1].ID {
		t.Errorf("last page = %+v", got)
	}
}

func TestAnotherTenantGetsNotFound(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	w := h.send(t, create("writer", "k", "n"))
	id := parse[struct{ ID string }](t, w.Body.Bytes()).ID
	if got := h.send(t, request{method: "GET", path: "/widgets/" + id, token: "reader"}); got.Code != http.StatusOK || got.Body.String() != w.Body.String() {
		t.Errorf("own tenant: %d %s, want the create response %s", got.Code, got.Body, w.Body)
	}
	if got := h.send(t, request{method: "GET", path: "/widgets/" + id, token: "other-tenant"}); got.Code != http.StatusNotFound {
		t.Errorf("other tenant: status %d, want 404", got.Code)
	}
}

func TestRequestID(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	for inbound, keep := range map[string]bool{"abc-123_x.y": true, strings.Repeat("a", 65): false, "a b": false, `a"}`: false} {
		w := h.send(t, request{method: "GET", path: "/widgets", token: "reader", header: map[string]string{"X-Request-Id": inbound}})
		if got := w.Header().Get("X-Request-Id"); (got == inbound) != keep || got == "" {
			t.Errorf("X-Request-Id %q was answered with %q", inbound, got)
		}
	}
}

func TestProbes(t *testing.T) {
	h := newHarness(t, slog.LevelDebug, nil)
	probe := func(path string) int { return h.send(t, request{method: "GET", path: path}).Code }
	if live, ready := probe("/livez"), probe("/readyz"); live != 200 || ready != 503 {
		t.Errorf("before the start: livez %d, readyz %d", live, ready)
	}
	h.ready.Started()
	if ready := probe("/readyz"); ready != 200 {
		t.Errorf("after the start: readyz %d", ready)
	}
	h.ready.Drain()
	if live, ready := probe("/livez"), probe("/readyz"); live != 200 || ready != 503 {
		t.Errorf("while draining: livez %d, readyz %d", live, ready)
	}
	if records := h.logs.Records(t); len(records) != 0 {
		t.Errorf("probes wrote log records: %v", records)
	}
	if points := h.histogram(t, "http.server.request.duration"); len(points) != 0 {
		t.Errorf("probes were counted: %v", points)
	}
}

func TestAccessRecord(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	h.send(t, request{method: "GET", path: someID + "?token=secret", token: "reader"})
	records := h.logs.Find(t, "request completed")
	raw, err := json.Marshal(records[0])
	if err != nil {
		t.Fatal(err)
	}
	testutil.SameShape(t, raw, "log-record.json")
	stamp, _ := records[0]["timestamp"].(string) //nolint:errcheck // SameShape checked the type
	if got := records[0]; got["http_route"] != "/widgets/{id}" || got["level"] != "info" || !strings.HasSuffix(stamp, "Z") {
		t.Errorf("record = %v", got)
	}
	if strings.Contains(string(raw), "secret") {
		t.Errorf("the record shows the query string: %s", raw)
	}
	point := h.histogram(t, "http.server.request.duration")[0]
	if route, _ := point.Attributes.Value("http.route"); route.AsString() != "/widgets/{id}" {
		t.Errorf("http.route = %q", route.AsString())
	}
}

// Above the limit, the service refuses at once. The probes still answer.
func TestOverload(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		release := make(chan struct{})
		h := newHarness(t, slog.LevelInfo, func(d *httpapi.Deps) {
			d.Widgets = brokenService{func(context.Context) error { <-release; return core.ErrNotFound }}
		})
		h.ready.Started()
		var busy sync.WaitGroup
		for range maxConcurrent {
			busy.Go(func() { h.send(t, request{method: "GET", path: "/widgets/" + validID, token: "reader"}) })
		}
		synctest.Wait()
		refused := h.send(t, request{method: "GET", path: "/widgets/" + validID, token: "reader"})
		if refused.Code != http.StatusServiceUnavailable || refused.Header().Get("Retry-After") == "" || !strings.Contains(refused.Body.String(), `"overloaded"`) {
			t.Errorf("answer above the limit = %d %v %s", refused.Code, refused.Header(), refused.Body)
		}
		if got := h.send(t, request{method: "GET", path: "/livez"}).Code; got != http.StatusOK {
			t.Errorf("/livez above the limit = %d", got)
		}
		close(release)
		busy.Wait()
		if got := h.send(t, request{method: "GET", path: "/widgets/" + validID, token: "reader"}).Code; got != http.StatusNotFound {
			t.Errorf("status after the load = %d", got)
		}
	})
}

func TestIdleConnectionsOutliveTheProxy(t *testing.T) {
	h := newHarness(t, slog.LevelInfo, nil)
	const longestProxy = 90 * time.Second // Traefik
	if h.server.IdleTimeout <= longestProxy {
		t.Errorf("IdleTimeout = %s, want more than %s", h.server.IdleTimeout, longestProxy)
	}
}

// The application log level must not silence the audit trail.
func TestAudit(t *testing.T) {
	h := newHarness(t, slog.LevelError, nil)
	h.send(t, request{method: "GET", path: "/widgets", header: map[string]string{"X-Forwarded-For": "203.0.113.9"}})
	h.send(t, create("reader", "k", "n"))
	h.send(t, create("writer", "k", "n"))
	h.send(t, create("writer", "k", "n")) // a replay changes nothing
	records := h.logs.Find(t, "audit event")
	got := make([]string, 0, len(records))
	for _, r := range records {
		if r["stream"] != "audit" || r["request_id"] == "" {
			t.Errorf("record = %v", r)
		}
		got = append(got, fmt.Sprintf("%v %v %v %v", r["source"], r["actor"], r["action"], r["result"]))
	}
	want := []string{"203.0.113.9  authenticate failure", "192.0.2.1 user-3 authorize denied", "192.0.2.1 user-1 widgets.create success"}
	if strings.Join(got, "|") != strings.Join(want, "|") {
		t.Errorf("audit trail = %q, want %q", got, want)
	}
}
