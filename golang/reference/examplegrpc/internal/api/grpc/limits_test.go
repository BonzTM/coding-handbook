package grpc_test

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"google.golang.org/genproto/googleapis/rpc/errdetails"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials/insecure"
	healthpb "google.golang.org/grpc/health/grpc_health_v1"
	reflectionpb "google.golang.org/grpc/reflection/grpc_reflection_v1"
	"google.golang.org/grpc/status"

	widgetv1 "github.com/example/examplegrpc/api/widget/v1"
	grpcapi "github.com/example/examplegrpc/internal/api/grpc"
	"github.com/example/examplegrpc/internal/config"
	"github.com/example/examplegrpc/internal/runtime"
	"github.com/example/examplegrpc/internal/telemetry"
)

func TestHealthGivesTheAnswerOfReadyz(t *testing.T) {
	missing := func(context.Context) error { return errors.New("no signing keys are loaded") }
	draining := telemetry.NewReadiness()
	draining.Started()
	draining.Drain()
	noKeys := telemetry.NewReadiness(missing)
	noKeys.Started()
	ready := telemetry.NewReadiness()
	ready.Started()
	for name, tc := range map[string]struct {
		readiness *telemetry.Readiness
		code      int
		state     servingStatus
	}{
		"starting":       {telemetry.NewReadiness(), http.StatusServiceUnavailable, healthpb.HealthCheckResponse_NOT_SERVING},
		"no signing key": {noKeys, http.StatusServiceUnavailable, healthpb.HealthCheckResponse_NOT_SERVING},
		"ready":          {ready, http.StatusOK, healthpb.HealthCheckResponse_SERVING},
		"draining":       {draining, http.StatusServiceUnavailable, healthpb.HealthCheckResponse_NOT_SERVING},
	} {
		t.Run(name, func(t *testing.T) {
			probe := httptest.NewRecorder()
			runtime.Probes(tc.readiness).ServeHTTP(probe, httptest.NewRequestWithContext(t.Context(), http.MethodGet, "/readyz", http.NoBody))
			if probe.Code != tc.code {
				t.Errorf("/readyz = %d, want %d", probe.Code, tc.code)
			}
			for method, ask := range healthMethods {
				for _, service := range []string{"", "widget.v1.WidgetService"} {
					// A new server for each question, so no earlier one updated the state.
					f := plain(t, func(d *grpcapi.Deps) { d.Readiness = tc.readiness })
					if got, err := ask(t.Context(), healthpb.NewHealthClient(f.conn), service); err != nil || got != tc.state {
						t.Errorf("%s(%q) = %v, %v, want %v", method, service, got, err, tc.state)
					}
				}
			}
		})
	}
}

type servingStatus = healthpb.HealthCheckResponse_ServingStatus

var healthMethods = map[string]func(context.Context, healthpb.HealthClient, string) (servingStatus, error){
	"Check": func(ctx context.Context, c healthpb.HealthClient, service string) (servingStatus, error) {
		got, err := c.Check(ctx, &healthpb.HealthCheckRequest{Service: service})
		return got.GetStatus(), err
	},
	"List": func(ctx context.Context, c healthpb.HealthClient, service string) (servingStatus, error) {
		got, err := c.List(ctx, &healthpb.HealthListRequest{})
		return got.GetStatuses()[service].GetStatus(), err
	},
	"Watch": func(ctx context.Context, c healthpb.HealthClient, service string) (servingStatus, error) {
		stream, err := c.Watch(ctx, &healthpb.HealthCheckRequest{Service: service})
		if err != nil {
			return 0, err
		}
		got, err := stream.Recv()
		return got.GetStatus(), err
	},
}

func TestACallOverTheLimitIsRefused(t *testing.T) {
	started, release := make(chan struct{}, 3), make(chan struct{})
	cfg := config.GRPCConfig{MaxConcurrentCalls: 1, CallTimeout: time.Minute}
	f := start(t, cfg, insecure.NewCredentials(), func(d *grpcapi.Deps) {
		d.Widgets = brokenService{func(ctx context.Context) error {
			started <- struct{}{}
			select {
			case <-release:
				return nil
			case <-ctx.Done():
				return ctx.Err()
			}
		}}
	})
	get := func() error {
		ctx, cancel := context.WithTimeout(as(t, "reader"), 10*time.Second)
		defer cancel()
		_, err := f.client.GetWidget(ctx, &widgetv1.GetWidgetRequest{Id: validID})
		return err
	}
	first := make(chan error, 1)
	go func() { first <- get() }()
	<-started

	refusal := status.Convert(get())
	if refusal.Code() != codes.ResourceExhausted || len(refusal.Details()) != 1 {
		t.Fatalf("the second call = %v, want RESOURCE_EXHAUSTED with a detail", refusal)
	}
	if hint, ok := refusal.Details()[0].(*errdetails.RetryInfo); !ok || hint.GetRetryDelay().AsDuration() <= 0 {
		t.Errorf("detail = %v, want a wait", refusal.Details()[0])
	}
	if _, err := healthpb.NewHealthClient(f.conn).Check(t.Context(), &healthpb.HealthCheckRequest{}); err != nil {
		t.Errorf("health of a busy server: %v", err)
	}
	close(release)
	if err := <-first; err != nil {
		t.Errorf("the call in progress: %v", err)
	}
	if err := get(); err != nil {
		t.Errorf("a call after the load: %v", err)
	}
}

// The client allows ten seconds and sends nothing, so only the limit of the server can
// end the stream.
func TestTheServerLimitEndsAWaitingStream(t *testing.T) {
	f := plain(t, nil)
	ctx, cancel := context.WithTimeout(as(t, "reader"), 10*time.Second)
	defer cancel()
	begin := time.Now()
	stream, err := reflectionpb.NewServerReflectionClient(f.conn).ServerReflectionInfo(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := stream.Recv(); status.Code(err) != codes.DeadlineExceeded || time.Since(begin) > 5*time.Second {
		t.Errorf("after %s: %v, want DEADLINE_EXCEEDED of the server", time.Since(begin), err)
	}
	if records := f.logs.Find(t, "call completed"); len(records) != 1 || records[0]["rpc_status"] != "DeadlineExceeded" {
		t.Errorf("access records = %v", records)
	}
}

func TestAWatchOutlivesTheCallLimit(t *testing.T) {
	const deadline = time.Second
	f := plain(t, nil) // a call may take 200 ms
	begin := time.Now()
	ctx, cancel := context.WithTimeout(t.Context(), deadline)
	defer cancel()
	stream, err := healthpb.NewHealthClient(f.conn).Watch(ctx, &healthpb.HealthCheckRequest{})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := stream.Recv(); err != nil {
		t.Fatal(err)
	}
	// The deadline also reaches the server, so either side can end the watch first.
	// Only the elapsed time shows that the call limit did not end it.
	if _, err := stream.Recv(); time.Since(begin) < deadline*9/10 {
		t.Errorf("the watch ended after %s: %v", time.Since(begin), err)
	}
}
