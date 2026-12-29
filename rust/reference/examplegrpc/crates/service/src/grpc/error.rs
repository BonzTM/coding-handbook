//! The one mapping from domain failures to gRPC status.

use examplegrpc_core::{InvalidCursor, StoreError, ValidationError, WidgetError};
use tonic::{Code, Status};
use tonic_types::{ErrorDetails, FieldViolation, StatusExt};
use tracing::error;

/// Maps a failed operation. Server faults are logged here and stay opaque.
pub(super) fn from_widget(failure: &WidgetError) -> Status {
    let code = match failure {
        WidgetError::Forbidden { .. } => Code::PermissionDenied,
        WidgetError::NotFound => Code::NotFound,
        WidgetError::AlreadyExists => Code::AlreadyExists,
        WidgetError::Storage(StoreError::Unavailable(_)) => {
            return fault(failure, Code::Unavailable, "try again later");
        }
        _ => return fault(failure, Code::Internal, "internal error"),
    };
    Status::new(code, failure.to_string())
}

fn fault(failure: &WidgetError, code: Code, message: &str) -> Status {
    let source: &dyn std::error::Error = failure;
    error!(error_type = "storage", error = source, "call failed");
    Status::new(code, message)
}

/// Reports each rejected field in a `google.rpc.BadRequest` detail.
pub(super) fn from_validation(failure: &ValidationError) -> Status {
    let violations: Vec<_> = failure
        .violations()
        .iter()
        .map(|violation| FieldViolation::new(violation.field, violation.message.clone()))
        .collect();
    Status::with_error_details(
        Code::InvalidArgument,
        "the request has invalid fields",
        ErrorDetails::with_bad_request(violations),
    )
}

pub(super) fn from_cursor(failure: InvalidCursor) -> Status {
    Status::with_error_details(
        Code::InvalidArgument,
        "the request has invalid fields",
        ErrorDetails::with_bad_request_violation("page_token", failure.to_string()),
    )
}
