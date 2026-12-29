//! Liveness, readiness, and metrics endpoints. They are not traced or logged.

use axum::{
    Extension,
    extract::State,
    http::{StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
};
use exampleservice_core::WidgetStore;
use tracing::warn;

use super::AppState;
use crate::metrics::{self, Metrics};

/// Reports that the process can answer. Checks no dependency.
pub(crate) async fn live() -> StatusCode {
    StatusCode::OK
}

/// Reports whether the process should receive traffic.
pub(crate) async fn ready<S: WidgetStore>(State(state): State<AppState<S>>) -> StatusCode {
    if state.stopping.is_cancelled() || !state.authenticator.is_ready() {
        return StatusCode::SERVICE_UNAVAILABLE;
    }
    match state.widgets.ready().await {
        Ok(()) => StatusCode::OK,
        Err(error) => {
            warn!(error = &error as &dyn std::error::Error, "not ready");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

/// Returns metrics in the Prometheus text format.
pub(crate) async fn metrics(Extension(metrics): Extension<Metrics>) -> Response {
    match metrics.encode() {
        Ok(text) => ([(CONTENT_TYPE, metrics::CONTENT_TYPE)], text).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
