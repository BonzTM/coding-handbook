package runtime

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/http"

	"google.golang.org/grpc"

	"github.com/example/examplegrpc/internal/telemetry"
)

// GRPC makes a grpc.Server a Server.
func GRPC(server *grpc.Server, listener net.Listener) Server {
	return &grpcServer{server: server, listener: listener}
}

type grpcServer struct {
	server   *grpc.Server
	listener net.Listener
}

func (s *grpcServer) Serve(context.Context) error {
	if err := s.server.Serve(s.listener); err != nil && !errors.Is(err, grpc.ErrServerStopped) {
		return fmt.Errorf("serve gRPC: %w", err)
	}
	return nil
}

// Stop waits for the accepted calls. GracefulStop has no deadline, so at the end
// of ctx a hard stop cancels the calls that are left.
func (s *grpcServer) Stop(ctx context.Context) error {
	done := make(chan struct{})
	go func() {
		s.server.GracefulStop()
		close(done)
	}()
	select {
	case <-done:
		return nil
	case <-ctx.Done():
		s.server.Stop()
		<-done
		return fmt.Errorf("stop gRPC: %w", ctx.Err())
	}
}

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
