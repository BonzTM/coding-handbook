package grpc

import (
	"context"
	"errors"
	"log/slog"
	"time"

	"google.golang.org/genproto/googleapis/rpc/errdetails"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
	"google.golang.org/protobuf/protoadapt"
	"google.golang.org/protobuf/types/known/durationpb"

	"github.com/example/examplegrpc/internal/core"
	"github.com/example/examplegrpc/internal/telemetry"
)

const (
	errorDomain        = "examplegrpc"
	overloadRetryDelay = time.Second
)

var errOverloaded = errors.New("too many calls in progress")

// toStatus is the only place that turns an error into a code. Its message is
// fixed text, because the text of an error can hold internal detail.
func toStatus(ctx context.Context, err error) *status.Status {
	if invalid, ok := errors.AsType[*core.ValidationError](err); ok {
		return withDetail(codes.InvalidArgument, "the request has an invalid field", &errdetails.BadRequest{
			FieldViolations: []*errdetails.BadRequest_FieldViolation{
				{Field: invalid.Field, Reason: invalid.Code, Description: invalid.Message},
			},
		})
	}
	switch {
	case errors.Is(ctx.Err(), context.Canceled):
		return status.New(codes.Canceled, "the client cancelled the call")
	case errors.Is(ctx.Err(), context.DeadlineExceeded), errors.Is(err, context.DeadlineExceeded):
		return status.New(codes.DeadlineExceeded, "the call did not complete in time")
	case errors.Is(err, core.ErrUnauthenticated):
		return status.New(codes.Unauthenticated, "a valid access token is required")
	case errors.Is(err, core.ErrForbidden):
		return status.New(codes.PermissionDenied, "the caller does not have the required role")
	case errors.Is(err, core.ErrNotFound):
		return status.New(codes.NotFound, "the widget does not exist")
	case errors.Is(err, core.ErrNameTaken):
		return withDetail(codes.AlreadyExists, "another widget already has this name",
			&errdetails.ErrorInfo{Reason: "WIDGET_NAME_TAKEN", Domain: errorDomain})
	case errors.Is(err, errOverloaded):
		// The detail tells this from a message over the size limit, which has the same
		// code and which no retry can help.
		return withDetail(codes.ResourceExhausted, "too many calls are in progress",
			&errdetails.RetryInfo{RetryDelay: durationpb.New(overloadRetryDelay)})
	case errors.Is(err, core.ErrUnavailable):
		return status.New(codes.Unavailable, "a required dependency does not answer")
	default:
		return status.New(codes.Internal, "internal error")
	}
}

func withDetail(code codes.Code, message string, detail protoadapt.MessageV1) *status.Status {
	plain := status.New(code, message)
	detailed, err := plain.WithDetails(detail)
	if err != nil {
		return plain
	}
	return detailed
}

// fail returns the status for err. It logs a server error and audits a denial.
func (s *server) fail(ctx context.Context, err error) error {
	st := toStatus(ctx, err)
	switch st.Code() { //nolint:exhaustive // the access record covers the other codes
	case codes.Internal, codes.Unavailable, codes.DeadlineExceeded:
		s.logger.LogAttrs(ctx, slog.LevelError, "call failed", telemetry.ErrorAttrs(err)...)
	case codes.PermissionDenied:
		caller, _ := core.PrincipalFrom(ctx)
		s.audit.Emit(ctx, telemetry.AuditEvent{
			Actor: caller.Subject, Tenant: caller.TenantID, Action: "authorize", Result: telemetry.AuditDenied,
		})
	}
	return st.Err()
}

// unauthenticated answers UNAUTHENTICATED for every invalid token, and
// UNAVAILABLE while no signing keys are loaded.
func (s *server) unauthenticated(ctx context.Context, err error) error {
	if errors.Is(err, core.ErrUnavailable) {
		return s.fail(ctx, err)
	}
	s.logger.LogAttrs(ctx, slog.LevelInfo, "authentication failed", telemetry.ErrorAttrs(err)...)
	s.audit.Emit(ctx, telemetry.AuditEvent{Action: "authenticate", Result: telemetry.AuditFailure})
	return s.fail(ctx, core.ErrUnauthenticated)
}
