// Package grpc is the gRPC adapter. It decodes a message, calls one use case and
// encodes the result.
package grpc

import (
	"context"
	"fmt"
	"log/slog"
	"net/netip"
	"time"

	"go.opentelemetry.io/contrib/instrumentation/google.golang.org/grpc/otelgrpc"
	"go.opentelemetry.io/contrib/instrumentation/google.golang.org/grpc/otelgrpc/filters"
	"go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/trace"
	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"
	healthpb "google.golang.org/grpc/health/grpc_health_v1"
	"google.golang.org/grpc/keepalive"
	"google.golang.org/grpc/reflection"
	"google.golang.org/protobuf/types/known/timestamppb"

	widgetv1 "github.com/example/examplegrpc/api/widget/v1"
	"github.com/example/examplegrpc/internal/config"
	"github.com/example/examplegrpc/internal/core"
	"github.com/example/examplegrpc/internal/telemetry"
)

// A connection-level load balancer sends every call of a connection to one
// instance. The age limit makes clients connect again and find new instances.
const (
	maxConnectionAge      = 5 * time.Minute
	maxConnectionAgeGrace = 30 * time.Second
	connectionTimeout     = 10 * time.Second
	// streamsAboveLimit is the room for health calls and for refusals. Without it, a
	// client with one connection waits in silence instead of a refusal.
	streamsAboveLimit = 100
)

type widgetService interface {
	CreateWidget(ctx context.Context, name string) (core.Widget, error)
	GetWidget(ctx context.Context, id string) (core.Widget, error)
	ListWidgets(ctx context.Context, after *core.Cursor, size int) (core.Page, error)
}

// Deps are the collaborators of the server.
type Deps struct {
	Widgets widgetService
	// Verifier is nil only when authentication is off.
	Verifier tokenVerifier
	// Readiness is the state behind /readyz.
	Readiness *telemetry.Readiness
	Logger    *slog.Logger
	Audit     *telemetry.AuditLogger
	Tracer    trace.TracerProvider
	Meter     metric.MeterProvider
}

type server struct {
	widgetv1.UnimplementedWidgetServiceServer

	widgets  widgetService
	verifier tokenVerifier
	logger   *slog.Logger
	audit    *telemetry.AuditLogger
	trusted  []netip.Prefix
	slots    chan struct{}
}

// New returns the gRPC server and its health service. Run the health service, shut it
// down when the drain starts, and end its watches before the graceful stop.
func New(cfg config.GRPCConfig, d Deps) (*grpc.Server, *Health, error) {
	creds := insecure.NewCredentials()
	if cfg.TLS.Enabled() {
		var err error
		if creds, err = transportCredentials(cfg.TLS); err != nil {
			return nil, nil, fmt.Errorf("load the TLS files: %w", err)
		}
	}
	s := &server{
		widgets: d.Widgets, verifier: d.Verifier, logger: d.Logger, audit: d.Audit, trusted: cfg.TrustedProxies,
		slots: make(chan struct{}, cfg.MaxConcurrentCalls),
	}

	// From outside to inside.
	layers := []layer{
		requestID, s.source, exceptHealth(accessLog(d.Logger)), recovery(d.Logger), exceptHealth(s.concurrency),
		exceptHealth(deadline(cfg.CallTimeout)), exceptHealth(s.authenticate),
	}
	options := []grpc.ServerOption{
		grpc.Creds(creds),
		grpc.StatsHandler(otelgrpc.NewServerHandler(
			otelgrpc.WithTracerProvider(d.Tracer), otelgrpc.WithMeterProvider(d.Meter),
			otelgrpc.WithFilter(filters.Not(filters.HealthCheck())),
		)),
		grpc.MaxRecvMsgSize(cfg.MaxMessageBytes),
		grpc.MaxConcurrentStreams(uint32(cfg.MaxConcurrentCalls) + streamsAboveLimit), //nolint:gosec // config limits the number
		grpc.ConnectionTimeout(connectionTimeout),
		grpc.KeepaliveParams(keepalive.ServerParameters{MaxConnectionAge: maxConnectionAge, MaxConnectionAgeGrace: maxConnectionAgeGrace}),
	}
	for _, l := range layers {
		options = append(options, grpc.ChainUnaryInterceptor(unary(l)), grpc.ChainStreamInterceptor(stream(l)))
	}
	options = append(options, grpc.ChainStreamInterceptor(interruptible))
	srv := grpc.NewServer(options...)
	widgetv1.RegisterWidgetServiceServer(srv, s)
	healthServer := newHealth(d.Readiness.Ready)
	healthpb.RegisterHealthServer(srv, healthServer)
	if cfg.Reflection {
		reflection.Register(srv)
	}
	return srv, healthServer, nil
}

func (s *server) CreateWidget(ctx context.Context, req *widgetv1.CreateWidgetRequest) (*widgetv1.CreateWidgetResponse, error) {
	w, err := s.widgets.CreateWidget(ctx, req.GetName())
	if err != nil {
		return nil, s.fail(ctx, err)
	}
	s.audit.Emit(ctx, telemetry.AuditEvent{
		Actor: actor(ctx), Tenant: w.TenantID, Action: "widgets.create", Resource: w.ID, Result: telemetry.AuditSuccess,
	})
	return &widgetv1.CreateWidgetResponse{Widget: toProto(w)}, nil
}

func (s *server) GetWidget(ctx context.Context, req *widgetv1.GetWidgetRequest) (*widgetv1.GetWidgetResponse, error) {
	w, err := s.widgets.GetWidget(ctx, req.GetId())
	if err != nil {
		return nil, s.fail(ctx, err)
	}
	return &widgetv1.GetWidgetResponse{Widget: toProto(w)}, nil
}

func (s *server) ListWidgets(ctx context.Context, req *widgetv1.ListWidgetsRequest) (*widgetv1.ListWidgetsResponse, error) {
	after, err := core.DecodeCursor(req.GetPageToken())
	if err != nil {
		return nil, s.fail(ctx, core.Invalid("page_token", core.CodeInvalidFormat, "Page token is not valid."))
	}
	page, err := s.widgets.ListWidgets(ctx, after, int(req.GetPageSize()))
	if err != nil {
		return nil, s.fail(ctx, err)
	}
	resp := &widgetv1.ListWidgetsResponse{Widgets: make([]*widgetv1.Widget, len(page.Widgets))}
	for i, w := range page.Widgets {
		resp.Widgets[i] = toProto(w)
	}
	if page.Next != nil {
		resp.NextPageToken = page.Next.Encode()
	}
	return resp, nil
}

func actor(ctx context.Context) string {
	caller, _ := core.PrincipalFrom(ctx)
	return caller.Subject
}

func toProto(w core.Widget) *widgetv1.Widget {
	return &widgetv1.Widget{Id: w.ID, Name: w.Name, CreatedAt: timestamppb.New(w.CreatedAt)}
}
