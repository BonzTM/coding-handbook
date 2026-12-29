//! The error envelope and the one place that renders and logs failures.

use std::{any::Any, borrow::Cow, error::Error, sync::Arc};

use axum::{
    Json,
    extract::Request,
    http::{
        HeaderValue, StatusCode,
        header::{CONTENT_LENGTH, CONTENT_TYPE, WWW_AUTHENTICATE},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use exampleservice_core::{InvalidCursor, ValidationError, ViolationCode, WidgetError};
use serde::Serialize;
use tracing::{error, info};

use super::observe::RequestId;
use crate::auth::Unauthenticated;

type Source = Box<dyn Error + Send + Sync>;

/// A failed request. Handlers return it; [`render`] turns it into a body.
#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: Cow<'static, str>,
    fields: Vec<FieldError>,
    source: Option<Source>,
}

/// Wire shape of every failure.
#[derive(Debug, Serialize)]
struct ErrorBody<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    fields: &'a [FieldError],
    request_id: &'a str,
}

#[derive(Debug, Serialize)]
struct FieldError {
    field: &'static str,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            fields: Vec::new(),
            source: None,
        }
    }

    fn with_source(mut self, source: impl Into<Source>) -> Self {
        self.source = Some(source.into());
        self
    }

    pub(crate) fn invalid_argument(message: impl Into<Cow<'static, str>>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "invalid_argument", message)
    }

    /// Describes a failure that only has a status, such as one produced by a
    /// middleware layer.
    pub(crate) fn from_status(status: StatusCode) -> Self {
        let (code, message) = match status {
            StatusCode::NOT_FOUND => ("route_not_found", "no such route"),
            StatusCode::METHOD_NOT_ALLOWED => ("method_not_allowed", "method not allowed"),
            StatusCode::PAYLOAD_TOO_LARGE => ("body_too_large", "request body is too large"),
            StatusCode::UNSUPPORTED_MEDIA_TYPE => {
                ("unsupported_media_type", "send application/json")
            }
            StatusCode::SERVICE_UNAVAILABLE => ("unavailable", "try again later"),
            status if status.is_client_error() => ("invalid_argument", "request is not valid"),
            _ => ("internal", "internal error"),
        };
        Self::new(status, code, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = self.status.into_response();
        if self.status == StatusCode::UNAUTHORIZED {
            // RFC 9110 requires a challenge on every 401.
            let challenge = HeaderValue::from_static("Bearer");
            response.headers_mut().insert(WWW_AUTHENTICATE, challenge);
        }
        response.extensions_mut().insert(Arc::new(self));
        response
    }
}

impl From<WidgetError> for ApiError {
    fn from(error: WidgetError) -> Self {
        let (status, code) = match &error {
            WidgetError::Forbidden { .. } => (StatusCode::FORBIDDEN, "forbidden"),
            WidgetError::NotFound => (StatusCode::NOT_FOUND, "widget_not_found"),
            WidgetError::AlreadyExists => (StatusCode::CONFLICT, "widget_already_exists"),
            WidgetError::InProgress => (StatusCode::CONFLICT, "request_in_progress"),
            WidgetError::IdempotencyKeyReused => {
                (StatusCode::UNPROCESSABLE_ENTITY, "idempotency_key_reused")
            }
            WidgetError::Storage(_) => {
                return Self::from_status(StatusCode::SERVICE_UNAVAILABLE).with_source(error);
            }
            _ => return Self::from_status(StatusCode::INTERNAL_SERVER_ERROR).with_source(error),
        };
        Self::new(status, code, error.to_string())
    }
}

impl From<ValidationError> for ApiError {
    fn from(error: ValidationError) -> Self {
        let mut rejected = Self::new(
            StatusCode::BAD_REQUEST,
            "validation_failed",
            "the request has invalid fields",
        );
        rejected.fields = error
            .violations()
            .iter()
            .map(|violation| FieldError {
                field: violation.field,
                code: match violation.code {
                    ViolationCode::Required => "required",
                    ViolationCode::TooLong => "too_long",
                    _ => "invalid_format",
                },
                message: violation.message.clone(),
            })
            .collect();
        rejected
    }
}

impl From<InvalidCursor> for ApiError {
    fn from(error: InvalidCursor) -> Self {
        Self::invalid_argument(error.to_string())
    }
}

impl From<Unauthenticated> for ApiError {
    fn from(error: Unauthenticated) -> Self {
        // The body never says which check failed.
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "a valid bearer token is required",
        )
        .with_source(error)
    }
}

/// Converts a caught panic. The panic hook has already logged it.
pub(crate) fn from_panic(_: Box<dyn Any + Send>) -> Response {
    ApiError::from_status(StatusCode::INTERNAL_SERVER_ERROR).into_response()
}

/// Logs a failed response once and writes the error envelope.
pub(crate) async fn render(request: Request, next: Next) -> Response {
    let request_id = request.extensions().get::<RequestId>().cloned();
    let response = next.run(request).await;
    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }
    let (mut parts, _) = response.into_parts();
    let failure = parts
        .extensions
        .remove::<Arc<ApiError>>()
        .unwrap_or_else(|| Arc::new(ApiError::from_status(status)));
    log(&failure);
    let body = Json(ErrorBody {
        code: failure.code,
        message: &failure.message,
        fields: &failure.fields,
        request_id: request_id.as_ref().map_or("", RequestId::as_str),
    });
    // Only the body is replaced. Headers such as `WWW-Authenticate` stay.
    parts.headers.remove(CONTENT_LENGTH);
    parts.headers.remove(CONTENT_TYPE);
    (status, parts.headers, body).into_response()
}

fn log(failure: &ApiError) {
    let source = failure
        .source
        .as_deref()
        .map(|source| -> &(dyn Error + 'static) { source });
    if failure.status.is_server_error() {
        error!(code = failure.code, error = source, "request failed");
    } else {
        info!(code = failure.code, error = source, "request rejected");
    }
}
