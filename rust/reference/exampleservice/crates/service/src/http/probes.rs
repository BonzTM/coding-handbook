//! Liveness and readiness. They are not traced, logged, or counted.

use std::error::Error;

use axum::{extract::State, http::StatusCode};
use exampleservice_core::WidgetStore;
use tracing::warn;

use super::AppState;

/// Reports that the process can answer. Checks no dependency, and stays the
/// same while the process drains.
pub(crate) async fn live() -> StatusCode {
    StatusCode::OK
}

/// Reports whether the process should receive traffic.
pub(crate) async fn ready<S: WidgetStore>(State(state): State<AppState<S>>) -> StatusCode {
    let check = async {
        let answer = state.widgets.ready().await;
        if let Err(error) = &answer {
            warn!(
                error_type = "storage",
                error = error as &dyn Error,
                "not ready"
            );
        }
        answer.is_ok()
    };
    if !state.draining.is_cancelled()
        && state.authenticator.is_ready()
        && state.storage.answer(check).await
    {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}
