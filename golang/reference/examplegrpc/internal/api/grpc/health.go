package grpc

import (
	"context"
	"sync"
	"time"

	"google.golang.org/grpc/health"
	healthpb "google.golang.org/grpc/health/grpc_health_v1"

	widgetv1 "github.com/example/examplegrpc/api/widget/v1"
)

// watchInterval is how long a client with an open Watch can miss a change.
const watchInterval = time.Second

// Health is the gRPC health service. It gives the same answer as /readyz. The server
// of the library alone says SERVING from the start.
type Health struct {
	*health.Server

	ready  func(context.Context) bool
	ending chan struct{}
	// EndWatches ends every Watch. An open one would hold the graceful stop.
	EndWatches func()
}

func newHealth(ready func(context.Context) bool) *Health {
	ending := make(chan struct{})
	return &Health{Server: health.NewServer(), ready: ready, ending: ending, EndWatches: sync.OnceFunc(func() { close(ending) })}
}

// Run tells the open watches about a change until ctx ends.
func (h *Health) Run(ctx context.Context) error {
	ticker := time.NewTicker(watchInterval)
	defer ticker.Stop()
	for {
		h.refresh(ctx)
		select {
		case <-ctx.Done():
			return nil
		case <-ticker.C:
		}
	}
}

func (h *Health) refresh(ctx context.Context) {
	state := healthpb.HealthCheckResponse_NOT_SERVING
	if h.ready(ctx) {
		state = healthpb.HealthCheckResponse_SERVING
	}
	for _, service := range []string{"", widgetv1.WidgetService_ServiceDesc.ServiceName} {
		h.SetServingStatus(service, state)
	}
}

// Check answers for the process or for one service.
func (h *Health) Check(ctx context.Context, req *healthpb.HealthCheckRequest) (*healthpb.HealthCheckResponse, error) {
	h.refresh(ctx)
	return h.Server.Check(ctx, req) //nolint:wrapcheck // the library returns a status
}

// List answers for every service.
func (h *Health) List(ctx context.Context, req *healthpb.HealthListRequest) (*healthpb.HealthListResponse, error) {
	h.refresh(ctx)
	return h.Server.List(ctx, req) //nolint:wrapcheck // the library returns a status
}

// Watch sends the state and each change of it.
func (h *Health) Watch(req *healthpb.HealthCheckRequest, stream healthpb.Health_WatchServer) error {
	ctx, cancel := context.WithCancel(stream.Context())
	defer cancel()
	go func() {
		select {
		case <-h.ending:
			cancel()
		case <-ctx.Done():
		}
	}()
	h.refresh(ctx)
	return h.Server.Watch(req, &watch{stream, ctx}) //nolint:wrapcheck // the library returns a status
}

type watch struct {
	healthpb.Health_WatchServer

	ctx context.Context //nolint:containedctx // grpc.ServerStream returns its context from a method
}

func (w *watch) Context() context.Context { return w.ctx }
