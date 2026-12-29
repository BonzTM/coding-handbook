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
		state     healthpb.HealthCheckResponse_ServingStatus
	}{
		"starting":       {telemetry.NewReadiness(), http.StatusServiceUnavailable, healthpb.HealthCheckResponse_NOT_SERVING},
		"no signing key": {noKeys, http.StatusServiceUnavailable, healthpb.HealthCheckResponse_NOT_SERVING},
		"ready":          {ready, http.StatusOK, healthpb.HealthCheckResponse_SERVING},
		"draining":       {draining, http.StatusServiceUnavailable, healthpb.HealthCheckResponse_NOT_SERVING},
	} {
		t.Run(name, func(t *testing.T) {
			f := plain(t, func(d *grpcapi.Deps) { d.Readiness = tc.readiness })
			probe := httptest.NewRecorder()
			runtime.Probes(tc.readiness).ServeHTTP(probe, httptest.NewRequestWithContext(t.Context(), http.MethodGet, "/readyz", http.NoBody))
			if probe.Code != tc.code {
				t.Errorf("/readyz = %d, want %d", probe.Code, tc.code)
			}
			client := healthpb.NewHealthClient(f.conn)
			for _, service := range []string{"", "widget.v1.WidgetService"} {
				req := &healthpb.HealthCheckRequest{Service: service}
				if got, err := client.Check(t.Context(), req); err != nil || got.GetStatus() != tc.state {
					t.Errorf("Check(%q) = %v, %v, want %v", service, got.GetStatus(), err, tc.state)
				}
				stream, err := client.Watch(t.Context(), req)
				if err != nil {
					t.Fatal(err)
				}
				if got, err := stream.Recv(); err != nil || got.GetStatus() != tc.state {
					t.Errorf("Watch(%q) = %v, %v, want %v", service, got.GetStatus(), err, tc.state)
				}
			}
			list, err := client.List(t.Context(), &healthpb.HealthListRequest{})
			if err != nil || list.GetStatuses()[""].GetStatus() != tc.state {
				t.Errorf("List() = %v, %v, want %v", list, err, tc.state)
			}
		})
	}
}

func TestACallOverTheLimitIsRefused(t *testing.T) {
	started, release := make(chan struct{}), make(chan struct{})
	cfg := config.GRPCConfig{MaxConcurrentCalls: 1, CallTimeout: time.Minute}
	f := start(t, cfg, insecure.NewCredentials(), func(d *grpcapi.Deps) {
		d.Widgets = brokenService{func(context.Context) error {
			started <- struct{}{}
			<-release
			return nil
		}}
	})
	get := func() error {
		_, err := f.client.GetWidget(as(t, "reader"), &widgetv1.GetWidgetRequest{Id: validID})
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
	go func() { <-started }()
	if err := get(); err != nil {
		t.Errorf("a call after the load: %v", err)
	}
}

// The client allows a minute and sends nothing, so only the limit of the server can
// end the stream.
func TestTheServerLimitEndsAWaitingStream(t *testing.T) {
	f := plain(t, nil)
	ctx, cancel := context.WithTimeout(as(t, "reader"), time.Minute)
	defer cancel()
	begin := time.Now()
	stream, err := reflectionpb.NewServerReflectionClient(f.conn).ServerReflectionInfo(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := stream.Recv(); status.Code(err) != codes.DeadlineExceeded || time.Since(begin) > 30*time.Second {
		t.Errorf("after %s: %v, want DEADLINE_EXCEEDED of the server", time.Since(begin), err)
	}
	if records := f.logs.Find(t, "call completed"); len(records) != 1 || records[0]["rpc_status"] != "DeadlineExceeded" {
		t.Errorf("access records = %v", records)
	}
}

func TestAWatchOutlivesTheCallLimit(t *testing.T) {
	f := plain(t, nil) // a call may take 200 ms
	ctx, cancel := context.WithTimeout(t.Context(), time.Second)
	defer cancel()
	stream, err := healthpb.NewHealthClient(f.conn).Watch(ctx, &healthpb.HealthCheckRequest{})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := stream.Recv(); err != nil {
		t.Fatal(err)
	}
	if _, err := stream.Recv(); ctx.Err() == nil {
		t.Errorf("the server ended the watch: %v", err)
	}
}
