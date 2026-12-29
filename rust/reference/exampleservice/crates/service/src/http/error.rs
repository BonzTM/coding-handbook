//! Problem documents, and the one place that renders and logs failures.

use std::{any::Any, borrow::Cow, error::Error, sync::Arc};

use axum::{
    extract::Request,
    http::{
        HeaderValue, StatusCode,
        header::{CONTENT_LENGTH, CONTENT_TYPE, RETRY_AFTER, WWW_AUTHENTICATE},
    },
    middleware::Next,
    response::{IntoResponse, Response},
};
use exampleservice_core::{InvalidIdempotencyKey, StoreError, ValidationError, WidgetError};
use serde::Serialize;
use tracing::{error, info};

use super::observe::RequestId;
use crate::auth::Unauthenticated;

type Source = Box<dyn Error + Send + Sync>;

const PROBLEM: HeaderValue = HeaderValue::from_static("application/problem+json");

/// A failed request. Handlers return it; [`render`] turns it into a body.
#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    code: &'static str,
    detail: Cow<'static, str>,
    errors: Vec<FieldError>,
    retry_soon: bool,
    source: Option<Source>,
}

/// Body of every failure, as RFC 9457 defines it.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Problem {
    /// Kind of the problem as a relative URI.
    #[serde(rename = "type")]
    kind: String,
    title: String,
    status: u16,
    detail: String,
    /// Stable value that clients branch on.
    code: &'static str,
    /// Same value as the `X-Request-Id` header.
    request_id: String,
    /// Present when `code` is `validation_failed`.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    #[schema(required = false)]
    errors: Vec<FieldError>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub(crate) struct FieldError {
    /// Path of the value as the client sent it, such as `items.0.quantity`.
    field: String,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, detail: impl Into<Cow<'static, str>>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
            errors: Vec::new(),
            retry_soon: false,
            source: None,
        }
    }

    fn with_source(mut self, source: impl Into<Source>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Tells the client to try again after a second.
    fn retry_soon(mut self) -> Self {
        self.retry_soon = true;
        self
    }

    pub(crate) fn overloaded() -> Self {
        let detail = "this instance has too many requests in progress";
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "overloaded", detail).retry_soon()
    }

    /// Describes a failure that only has a status, such as one produced by a
    /// middleware layer.
    pub(crate) fn from_status(status: StatusCode) -> Self {
        let (code, detail) = match status {
            StatusCode::BAD_REQUEST => ("malformed_request", "the request cannot be read"),
            StatusCode::NOT_FOUND => ("not_found", "no such resource"),
            StatusCode::METHOD_NOT_ALLOWED => (
                "method_not_allowed",
                "the route does not support this method",
            ),
            StatusCode::PAYLOAD_TOO_LARGE => ("payload_too_large", "the body is too large"),
            StatusCode::UNSUPPORTED_MEDIA_TYPE => {
                ("unsupported_media_type", "send application/json")
            }
            StatusCode::SERVICE_UNAVAILABLE => {
                ("dependency_unavailable", "a required dependency failed")
            }
            StatusCode::GATEWAY_TIMEOUT => (
                "deadline_exceeded",
                "the request took longer than the service allows",
            ),
            status if status.is_client_error() => ("malformed_request", "the request is invalid"),
            _ => ("internal_error", "the service failed"),
        };
        Self::new(status, code, detail)
    }

    fn problem(&self, request_id: &str) -> Problem {
        Problem {
            kind: format!("/problems/{}", self.code.replace('_', "-")),
            title: title(self.code),
            status: self.status.as_u16(),
            detail: self.detail.clone().into_owned(),
            code: self.code,
            request_id: request_id.to_owned(),
            errors: self.errors.clone(),
        }
    }
}

/// Turns `version_conflict` into `Version conflict`.
fn title(code: &str) -> String {
    let mut letters = code.chars().map(|letter| match letter {
        '_' => ' ',
        letter => letter,
    });
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = self.status.into_response();
        let headers = response.headers_mut();
        if self.status == StatusCode::UNAUTHORIZED {
            // RFC 9110 requires a challenge on every 401.
            headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        if self.retry_soon {
            headers.insert(RETRY_AFTER, HeaderValue::from_static("1"));
        }
        response.extensions_mut().insert(Arc::new(self));
        response
    }
}

impl From<WidgetError> for ApiError {
    fn from(error: WidgetError) -> Self {
        let (status, code) = match &error {
            WidgetError::Forbidden { .. } => (StatusCode::FORBIDDEN, "forbidden"),
            WidgetError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            WidgetError::NameTaken => (StatusCode::CONFLICT, "widget_name_taken"),
            WidgetError::InProgress => {
                let code = "idempotency_in_progress";
                return Self::new(StatusCode::CONFLICT, code, error.to_string()).retry_soon();
            }
            WidgetError::IdempotencyKeyReused => {
                (StatusCode::UNPROCESSABLE_ENTITY, "idempotency_key_reused")
            }
            WidgetError::Storage(StoreError::Unavailable(_)) => {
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
            "one or more fields are invalid",
        );
        let violations = error.violations().iter();
        rejected.errors = violations
            .map(|violation| FieldError {
                field: violation.field.clone().into_owned(),
                code: violation.code.as_str(),
                message: violation.message.clone().into_owned(),
            })
            .collect();
        rejected
    }
}

impl From<InvalidIdempotencyKey> for ApiError {
    fn from(error: InvalidIdempotencyKey) -> Self {
        let code = "idempotency_key_invalid";
        Self::new(StatusCode::BAD_REQUEST, code, error.to_string())
    }
}

impl From<Unauthenticated> for ApiError {
    fn from(error: Unauthenticated) -> Self {
        // The body never says which check failed.
        let detail = "a valid bearer token is required";
        Self::new(StatusCode::UNAUTHORIZED, "unauthenticated", detail).with_source(error)
    }
}

/// Converts a caught panic. The panic hook has already logged it.
pub(crate) fn from_panic(_: Box<dyn Any + Send>) -> Response {
    ApiError::from_status(StatusCode::INTERNAL_SERVER_ERROR).into_response()
}

/// Logs a failed response once and writes the problem document.
pub(crate) async fn render(request: Request, next: Next) -> Response {
    let request_id = request.extensions().get::<RequestId>().cloned();
    let response = next.run(request).await;
    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }
    let (mut parts, _) = response.into_parts();
    let failure = parts.extensions.remove::<Arc<ApiError>>();
    let failure = failure.unwrap_or_else(|| Arc::new(ApiError::from_status(status)));
    log(&failure);
    let problem = failure.problem(request_id.as_ref().map_or("", RequestId::as_str));
    // Only the body is replaced. Headers such as `Allow` stay.
    parts.headers.remove(CONTENT_LENGTH);
    parts.headers.insert(CONTENT_TYPE, PROBLEM);
    let body = serde_json::to_vec(&problem).unwrap_or_default();
    (status, parts.headers, body).into_response()
}

fn log(failure: &ApiError) {
    let source = failure.source.as_deref();
    let error = source.map(|source| -> &(dyn Error + 'static) { source });
    if failure.status.is_server_error() {
        error!(error_type = failure.code, error, "request failed");
    } else {
        info!(code = failure.code, error, "request rejected");
    }
}
