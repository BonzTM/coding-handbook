package grpc_test

import (
	"cmp"
	"context"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net"
	"strings"
	"testing"
	"time"
	"uuid"

	sdkmetric "go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/metric/metricdata"
	sdktrace "go.opentelemetry.io/otel/sdk/trace"
	"google.golang.org/genproto/googleapis/rpc/errdetails"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/credentials"
	"google.golang.org/grpc/credentials/insecure"
	healthpb "google.golang.org/grpc/health/grpc_health_v1"
	"google.golang.org/grpc/metadata"
	reflectionpb "google.golang.org/grpc/reflection/grpc_reflection_v1"
	"google.golang.org/grpc/status"
	"google.golang.org/grpc/test/bufconn"

	widgetv1 "github.com/example/examplegrpc/api/widget/v1"
	grpcapi "github.com/example/examplegrpc/internal/api/grpc"
	"github.com/example/examplegrpc/internal/config"
	"github.com/example/examplegrpc/internal/core"
	"github.com/example/examplegrpc/internal/db"
	"github.com/example/examplegrpc/internal/telemetry"
	"github.com/example/examplegrpc/internal/testutil"
)

const (
	bufferSize = 1 << 16
	validID    = "0197a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"
)

type callers map[string]core.Principal

func (c callers) Verify(_ context.Context, raw string) (core.Principal, error) {
	if raw == "keys-not-loaded" {
		return core.Principal{}, core.ErrUnavailable
	}
	if p, ok := c[raw]; ok {
		return p, nil
	}
	return core.Principal{}, errors.New("forged")
}

var knownCallers = callers{
	"writer":       {Subject: "user-1", TenantID: "tenant-1", Roles: []core.Role{core.RoleReader, core.RoleWriter}},
	"reader":       {Subject: "user-2", TenantID: "tenant-1", Roles: []core.Role{core.RoleReader}},
	"other-tenant": {Subject: "user-3", TenantID: "tenant-2", Roles: []core.Role{core.RoleReader, core.RoleWriter}},
}

type fixture struct {
	server *grpc.Server
	conn   *grpc.ClientConn
	client widgetv1.WidgetServiceClient
	logs   *testutil.Lines
}

func start(t *testing.T, cfg config.GRPCConfig, creds credentials.TransportCredentials, change func(*grpcapi.Deps)) *fixture {
	t.Helper()
	id := telemetry.Identity{Service: "examplegrpc", Version: "v1", Environment: "test"}
	f := &fixture{logs: &testutil.Lines{}}
	deps := grpcapi.Deps{
		Widgets:  core.NewService(&db.Memory{}, testutil.NewClock().Now, func() string { return uuid.NewV7().String() }),
		Verifier: knownCallers, Readiness: telemetry.NewReadiness(),
		Logger: telemetry.NewLogger(f.logs, id, slog.LevelInfo),
		Audit:  telemetry.NewAuditLogger(f.logs, id),
		Tracer: sdktrace.NewTracerProvider(),
		Meter:  sdkmetric.NewMeterProvider(),
	}
	deps.Readiness.Started()
	if change != nil {
		change(&deps)
	}
	cfg.CallTimeout = cmp.Or(cfg.CallTimeout, 200*time.Millisecond)
	cfg.MaxConcurrentCalls = cmp.Or(cfg.MaxConcurrentCalls, 10)
	cfg.MaxMessageBytes = 1 << 20
	server, _, err := grpcapi.New(cfg, deps)
	if err != nil {
		t.Fatal(err)
	}
	f.server = server
	listener := bufconn.Listen(bufferSize)
	served := make(chan error, 1)
	go func() { served <- server.Serve(listener) }()
	f.conn, err = grpc.NewClient("passthrough:///localhost",
		grpc.WithContextDialer(func(ctx context.Context, _ string) (net.Conn, error) { return listener.DialContext(ctx) }),
		grpc.WithTransportCredentials(creds))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		closeErr := f.conn.Close()
		server.Stop()
		if err := errors.Join(closeErr, <-served); err != nil {
			t.Error(err)
		}
	})
	f.client = widgetv1.NewWidgetServiceClient(f.conn)
	return f
}

func plain(t *testing.T, change func(*grpcapi.Deps)) *fixture {
	t.Helper()
	return start(t, config.GRPCConfig{Reflection: true}, insecure.NewCredentials(), change)
}

func as(t *testing.T, token string) context.Context {
	t.Helper()
	if token == "" {
		return t.Context()
	}
	return metadata.AppendToOutgoingContext(t.Context(), "authorization", "Bearer "+token)
}

type brokenService struct{ get func(context.Context) error }

func (brokenService) CreateWidget(context.Context, string) (core.Widget, error) {
	return core.Widget{}, errors.New("not used")
}

func (b brokenService) GetWidget(ctx context.Context, _ string) (core.Widget, error) {
	return core.Widget{}, b.get(ctx)
}

func (brokenService) ListWidgets(context.Context, *core.Cursor, int) (core.Page, error) {
	return core.Page{}, errors.New("not used")
}

func TestFailures(t *testing.T) {
	create := func(name string) func(context.Context, *fixture) error {
		return func(ctx context.Context, f *fixture) error {
			_, err := f.client.CreateWidget(ctx, &widgetv1.CreateWidgetRequest{Name: name})
			return err
		}
	}
	get := func(id string) func(context.Context, *fixture) error {
		return func(ctx context.Context, f *fixture) error {
			_, err := f.client.GetWidget(ctx, &widgetv1.GetWidgetRequest{Id: id})
			return err
		}
	}
	list := func(req *widgetv1.ListWidgetsRequest) func(context.Context, *fixture) error {
		return func(ctx context.Context, f *fixture) error {
			_, err := f.client.ListWidgets(ctx, req)
			return err
		}
	}
	for name, tc := range map[string]struct {
		token string
		call  func(context.Context, *fixture) error
		get   func(context.Context) error
		code  codes.Code
		field string
	}{
		"no token":         {"", get(validID), nil, codes.Unauthenticated, ""},
		"bad token":        {"forged", get(validID), nil, codes.Unauthenticated, ""},
		"keys not loaded":  {"keys-not-loaded", get(validID), nil, codes.Unavailable, ""},
		"missing role":     {"reader", create("n"), nil, codes.PermissionDenied, ""},
		"absent widget":    {"reader", get(validID), nil, codes.NotFound, ""},
		"ID is not a UUID": {"reader", get("1"), nil, codes.NotFound, ""},
		"no name":          {"writer", create(""), nil, codes.InvalidArgument, "name:required"},
		"long name":        {"writer", create(strings.Repeat("n", 129)), nil, codes.InvalidArgument, "name:too_long"},
		"bad page size":    {"reader", list(&widgetv1.ListWidgetsRequest{PageSize: -1}), nil, codes.InvalidArgument, "page_size:out_of_range"},
		"bad page token":   {"reader", list(&widgetv1.ListWidgetsRequest{PageToken: "x"}), nil, codes.InvalidArgument, "page_token:invalid_format"},
		"unexpected error": {"reader", get(validID), func(context.Context) error { return errors.New("SELECT secret") }, codes.Internal, ""},
		"panic":            {"reader", get(validID), func(context.Context) error { panic("SELECT secret") }, codes.Internal, ""},
		"no answer":        {"reader", get(validID), func(ctx context.Context) error { <-ctx.Done(); return errors.New("driver") }, codes.DeadlineExceeded, ""},
	} {
		t.Run(name, func(t *testing.T) {
			f := plain(t, func(d *grpcapi.Deps) {
				if tc.get != nil {
					d.Widgets = brokenService{tc.get}
				}
			})
			st := status.Convert(tc.call(as(t, tc.token), f))
			if st.Code() != tc.code || strings.Contains(st.Message(), "SELECT") {
				t.Errorf("status = %v, want %v", st, tc.code)
			}
			if tc.field != "" {
				bad, ok := st.Details()[0].(*errdetails.BadRequest)
				if !ok || bad.GetFieldViolations()[0].GetField()+":"+bad.GetFieldViolations()[0].GetReason() != tc.field {
					t.Errorf("details = %v, want %s", st.Details(), tc.field)
				}
			}
			records := f.logs.Find(t, "call completed")
			if len(records) != 1 || records[0]["rpc_status"] != tc.code.String() || records[0]["request_id"] == nil {
				t.Errorf("access records = %v", records)
			}
		})
	}
}

// gRPC answers HTTP 200 for a failure, so only this metric shows it. An alert selects
// on these names, so a dependency update that renames one must fail here.
func TestAFailedCallIsInTheServerMetric(t *testing.T) {
	reader := sdkmetric.NewManualReader()
	f := plain(t, func(d *grpcapi.Deps) { d.Meter = sdkmetric.NewMeterProvider(sdkmetric.WithReader(reader)) })
	if _, err := f.client.GetWidget(as(t, "reader"), &widgetv1.GetWidgetRequest{Id: validID}); status.Code(err) != codes.NotFound {
		t.Fatal(err)
	}
	if _, err := healthpb.NewHealthClient(f.conn).Check(t.Context(), &healthpb.HealthCheckRequest{}); err != nil {
		t.Fatal(err)
	}
	// gRPC records a call after it sent the status, so the client can be first.
	f.server.GracefulStop()
	var got metricdata.ResourceMetrics
	if err := reader.Collect(t.Context(), &got); err != nil {
		t.Fatal(err)
	}
	var calls []string
	for _, scope := range got.ScopeMetrics {
		for _, m := range scope.Metrics {
			data, ok := m.Data.(metricdata.Histogram[float64])
			if m.Name != "rpc.server.call.duration" || !ok {
				continue
			}
			for _, point := range data.DataPoints {
				method, _ := point.Attributes.Value("rpc.method")
				code, _ := point.Attributes.Value("rpc.status_code")
				calls = append(calls, method.AsString()+" "+code.AsString())
			}
		}
	}
	if want := "widget.v1.WidgetService/GetWidget NOT_FOUND"; len(calls) != 1 || calls[0] != want {
		t.Errorf("rpc.server.call.duration has %q, want only %q", calls, want)
	}
}

func TestWidgetLifecycle(t *testing.T) {
	f := plain(t, nil)
	var header metadata.MD
	ctx := metadata.AppendToOutgoingContext(as(t, "writer"), "x-request-id", "req-1")
	created, err := f.client.CreateWidget(ctx, &widgetv1.CreateWidgetRequest{Name: "a"}, grpc.Header(&header))
	if err != nil {
		t.Fatal(err)
	}
	if got := header.Get("x-request-id"); len(got) != 1 || got[0] != "req-1" {
		t.Errorf("x-request-id = %v", got)
	}
	_, err = f.client.CreateWidget(as(t, "writer"), &widgetv1.CreateWidgetRequest{Name: "a"})
	if st := status.Convert(err); st.Code() != codes.AlreadyExists || len(st.Details()) != 1 {
		t.Errorf("duplicate = %v", st)
	}
	for _, name := range []string{"b", "c"} {
		if _, err = f.client.CreateWidget(as(t, "writer"), &widgetv1.CreateWidgetRequest{Name: name}); err != nil {
			t.Fatal(err)
		}
	}
	first, err := f.client.ListWidgets(as(t, "reader"), &widgetv1.ListWidgetsRequest{PageSize: 2})
	if err != nil || len(first.GetWidgets()) != 2 || first.GetNextPageToken() == "" {
		t.Fatalf("first page = %v, %v", first, err)
	}
	last, err := f.client.ListWidgets(as(t, "reader"), &widgetv1.ListWidgetsRequest{PageSize: 2, PageToken: first.GetNextPageToken()})
	if err != nil || len(last.GetWidgets()) != 1 || last.GetNextPageToken() != "" {
		t.Errorf("last page = %v, %v", last, err)
	}
	if _, err = f.client.GetWidget(as(t, "other-tenant"), &widgetv1.GetWidgetRequest{Id: created.GetWidget().GetId()}); status.Code(err) != codes.NotFound {
		t.Errorf("another tenant: %v", err)
	}
}

// The platform probes health without a token. Every other method needs one,
// also when it is a stream.
func TestOnlyHealthSkipsAuthentication(t *testing.T) {
	f := plain(t, nil)
	if _, err := healthpb.NewHealthClient(f.conn).Check(t.Context(), &healthpb.HealthCheckRequest{}); err != nil {
		t.Errorf("health check: %v", err)
	}
	if records := f.logs.Records(t); len(records) != 0 {
		t.Errorf("the health check wrote %v", records)
	}
	for token, want := range map[string]codes.Code{"": codes.Unauthenticated, "reader": codes.OK} {
		s, err := reflectionpb.NewServerReflectionClient(f.conn).ServerReflectionInfo(as(t, token))
		if err != nil {
			t.Fatal(err)
		}
		request := &reflectionpb.ServerReflectionRequest{MessageRequest: &reflectionpb.ServerReflectionRequest_ListServices{}}
		// Send returns io.EOF when the server has already refused the stream. Recv has the status.
		if err := s.Send(request); err != nil && !errors.Is(err, io.EOF) {
			t.Fatal(err)
		}
		if _, err := s.Recv(); status.Code(err) != want {
			t.Errorf("stream with token %q: %v, want %v", token, err, want)
		}
	}
}

func TestAudit(t *testing.T) {
	f := plain(t, nil)
	_, denied := f.client.CreateWidget(as(t, "reader"), &widgetv1.CreateWidgetRequest{Name: "a"})
	_, failed := f.client.CreateWidget(as(t, "forged"), &widgetv1.CreateWidgetRequest{Name: "a"})
	_, succeeded := f.client.CreateWidget(as(t, "writer"), &widgetv1.CreateWidgetRequest{Name: "a"})
	if denied == nil || failed == nil || succeeded != nil {
		t.Fatal(denied, failed, succeeded)
	}
	records := f.logs.Find(t, "audit event")
	got := make([]string, len(records))
	for i, r := range records {
		got[i] = fmt.Sprint(r["source"], " ", r["result"])
	}
	if strings.Join(got, "|") != "bufconn denied|bufconn failure|bufconn success" {
		t.Errorf("audit trail = %v", records)
	}
}
