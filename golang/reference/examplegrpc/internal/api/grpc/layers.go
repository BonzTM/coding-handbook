package grpc

import (
	"context"
	"log/slog"
	"regexp"
	"runtime/debug"
	"strings"
	"time"
	"uuid"

	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/metadata"
	"google.golang.org/grpc/peer"
	"google.golang.org/grpc/status"

	"github.com/example/examplegrpc/internal/core"
	"github.com/example/examplegrpc/internal/telemetry"
)

// layer is one cross-cutting step around a call. One layer serves unary calls
// and streams, so a new stream cannot miss a step.
type layer func(ctx context.Context, method string, next func(context.Context) error) error

func unary(l layer) grpc.UnaryServerInterceptor {
	return func(ctx context.Context, req any, info *grpc.UnaryServerInfo, handler grpc.UnaryHandler) (any, error) {
		var resp any
		err := l(ctx, info.FullMethod, func(ctx context.Context) error {
			var err error
			resp, err = handler(ctx, req)
			return err
		})
		if err != nil {
			return nil, err
		}
		return resp, nil
	}
}

func stream(l layer) grpc.StreamServerInterceptor {
	return func(srv any, ss grpc.ServerStream, info *grpc.StreamServerInfo, handler grpc.StreamHandler) error {
		return l(ss.Context(), info.FullMethod, func(ctx context.Context) error {
			return handler(srv, streamWithContext{ServerStream: ss, ctx: ctx})
		})
	}
}

// streamWithContext gives the handler the context of the layers. A gRPC stream
// carries its context by design.
type streamWithContext struct {
	grpc.ServerStream

	ctx context.Context //nolint:containedctx // grpc.ServerStream returns its context from a method
}

func (s streamWithContext) Context() context.Context { return s.ctx }

// interruptible ends a stream that waits for its client at the deadline of the
// server. The stream of gRPC knows only the deadline of the client.
func interruptible(srv any, ss grpc.ServerStream, info *grpc.StreamServerInfo, handler grpc.StreamHandler) error {
	if isHealthCheck(info.FullMethod) {
		return handler(srv, ss)
	}
	return handler(srv, interruptibleStream{ss})
}

type interruptibleStream struct{ grpc.ServerStream }

func (s interruptibleStream) RecvMsg(m any) error {
	return within(s.Context(), func() error { return s.ServerStream.RecvMsg(m) })
}

func (s interruptibleStream) SendMsg(m any) error {
	return within(s.Context(), func() error { return s.ServerStream.SendMsg(m) })
}

// within returns at the end of ctx. The work then ends with the stream, after the
// handler returned.
func within(ctx context.Context, work func() error) error {
	done := make(chan error, 1)
	go func() { done <- work() }()
	select {
	case err := <-done:
		return err
	case <-ctx.Done():
		return status.FromContextError(ctx.Err()).Err()
	}
}

func isHealthCheck(method string) bool { return strings.HasPrefix(method, "/grpc.health.v1.Health/") }

// exceptHealth lets the platform probe a busy service, without a token and without a
// log record for each probe. A Watch stays open longer than a call.
func exceptHealth(l layer) layer {
	return func(ctx context.Context, method string, next func(context.Context) error) error {
		if isHealthCheck(method) {
			return next(ctx)
		}
		return l(ctx, method, next)
	}
}

func first(ctx context.Context, name string) string {
	if values := metadata.ValueFromIncomingContext(ctx, name); len(values) > 0 {
		return values[0]
	}
	return ""
}

var validRequestID = regexp.MustCompile(`^[A-Za-z0-9._-]{1,64}$`)

// requestID accepts a safe inbound ID or creates one, and returns it.
func requestID(ctx context.Context, _ string, next func(context.Context) error) error {
	id := first(ctx, "x-request-id")
	if !validRequestID.MatchString(id) {
		id = uuid.NewV7().String()
	}
	if err := grpc.SetHeader(ctx, metadata.Pairs("x-request-id", id)); err != nil {
		return status.Error(codes.Internal, "internal error")
	}
	return next(telemetry.WithRequestID(ctx, id))
}

// source puts the client address in the context for the audit trail.
func (s *server) source(ctx context.Context, _ string, next func(context.Context) error) error {
	address := ""
	if p, ok := peer.FromContext(ctx); ok {
		address = telemetry.ClientAddress(p.Addr.String(), metadata.ValueFromIncomingContext(ctx, "x-forwarded-for"), s.trusted)
	}
	return next(telemetry.WithSource(ctx, address))
}

func accessLog(logger *slog.Logger) layer {
	return func(ctx context.Context, method string, next func(context.Context) error) error {
		start := time.Now()
		err := next(ctx)
		logger.LogAttrs(ctx, slog.LevelInfo, "call completed",
			slog.String("rpc_method", method),
			slog.String("rpc_status", status.Code(err).String()),
			slog.Float64("duration_ms", float64(time.Since(start).Microseconds())/1000),
		)
		return err
	}
}

func recovery(logger *slog.Logger) layer {
	return func(ctx context.Context, _ string, next func(context.Context) error) (err error) {
		defer func() {
			if cause := recover(); cause != nil {
				logger.LogAttrs(ctx, slog.LevelError, "handler panicked",
					slog.String("error_type", "panic"),
					slog.String("error_message", telemetry.PanicText(cause)),
					slog.String("error_stack", string(debug.Stack())),
				)
				err = status.Error(codes.Internal, "internal error")
			}
		}()
		return next(ctx)
	}
}

// concurrency refuses a call when too many are in progress. A queue would make every
// call slow.
func (s *server) concurrency(ctx context.Context, _ string, next func(context.Context) error) error {
	select {
	case s.slots <- struct{}{}:
		defer func() { <-s.slots }()
		return next(ctx)
	default:
		return s.fail(ctx, errOverloaded)
	}
}

// deadline limits every call, also when the client sends no deadline.
func deadline(limit time.Duration) layer {
	return func(ctx context.Context, _ string, next func(context.Context) error) error {
		ctx, cancel := context.WithTimeout(ctx, limit)
		defer cancel()
		return next(ctx)
	}
}

type tokenVerifier interface {
	Verify(ctx context.Context, raw string) (core.Principal, error)
}

// developmentCaller exists only while authentication is off. Config allows that
// only in development and test.
var developmentCaller = core.Principal{
	Subject:  "local-development",
	TenantID: "local-development",
	Roles:    []core.Role{core.RoleReader, core.RoleWriter},
}

// authenticate puts the caller in the context. The use cases check the role.
func (s *server) authenticate(ctx context.Context, _ string, next func(context.Context) error) error {
	if s.verifier == nil {
		return next(core.WithPrincipal(ctx, developmentCaller))
	}
	scheme, token, _ := strings.Cut(first(ctx, "authorization"), " ")
	if !strings.EqualFold(scheme, "Bearer") || token == "" {
		return s.unauthenticated(ctx, core.ErrUnauthenticated)
	}
	caller, err := s.verifier.Verify(ctx, token)
	if err != nil {
		return s.unauthenticated(ctx, err)
	}
	return next(core.WithPrincipal(ctx, caller))
}
