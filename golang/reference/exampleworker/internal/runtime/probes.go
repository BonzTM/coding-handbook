package runtime

import (
	"net/http"

	"github.com/example/exampleworker/internal/telemetry"
)

// Probes returns the HTTP handler of /livez and /readyz for a process that is
// not an HTTP service.
func Probes(readiness *telemetry.Readiness) http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /livez", func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(http.StatusOK) })
	mux.HandleFunc("GET /readyz", func(w http.ResponseWriter, r *http.Request) {
		if !readiness.Ready(r.Context()) {
			w.WriteHeader(http.StatusServiceUnavailable)
			return
		}
		w.WriteHeader(http.StatusOK)
	})
	return mux
}
