package http

import (
	"context"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	noopmetric "go.opentelemetry.io/otel/metric/noop"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/db"
	"github.com/example/exampleservice/internal/telemetry"
	"github.com/example/exampleservice/internal/testutil"
)

// The reference has no create with a value in its path. This route has one, because
// idempotent gets copied to such routes.
func TestTheKeyBelongsToOnePathAndQuery(t *testing.T) {
	copies := 0
	s := &Server{
		writes: db.NewMemory(time.Now), logger: slog.New(slog.DiscardHandler),
		audit:          telemetry.NewAuditLogger(&testutil.Lines{}, telemetry.Identity{}),
		widgetsCreated: noopmetric.Int64Counter{},
	}
	mux := http.NewServeMux()
	mux.Handle("POST /widgets/{id}/copies", s.idempotent("widgets.copy", func(context.Context, core.Writer, []byte) (created, error) {
		copies++
		return created{body: map[string]int{"copy": copies}}, nil
	}))
	send := func(target string) (int, string) {
		req := httptest.NewRequestWithContext(t.Context(), http.MethodPost, target, strings.NewReader(`{}`))
		req.Header.Set("Content-Type", "application/json")
		req.Header.Set("Idempotency-Key", "k")
		w := httptest.NewRecorder()
		mux.ServeHTTP(w, req)
		return w.Code, w.Body.String()
	}
	_, first := send("/widgets/1/copies?size=2&color=red")
	if code, again := send("/widgets/1/copies?color=red&size=2"); code != http.StatusCreated || again != first {
		t.Errorf("the same request with its query in another order: %d %s", code, again)
	}
	for _, other := range []string{"/widgets/2/copies?size=2&color=red", "/widgets/1/copies?size=3&color=red", "/widgets/1/copies"} {
		if code, body := send(other); code != http.StatusUnprocessableEntity || !strings.Contains(body, "idempotency_key_reused") {
			t.Errorf("%s with the same key: %d %s", other, code, body)
		}
	}
	if copies != 1 {
		t.Errorf("%d copies, want 1", copies)
	}
}
