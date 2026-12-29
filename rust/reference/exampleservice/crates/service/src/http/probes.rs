//! Liveness and readiness. They are not traced, logged, or counted.

use std::{error::Error, time::Duration};

use axum::{extract::State, http::StatusCode};
use exampleservice_core::WidgetStore;
use tokio::{
    sync::Mutex,
    time::{Instant, timeout},
};
use tracing::warn;

use super::AppState;

const CHECK_LIMIT: Duration = Duration::from_secs(1);
/// Probes can come from many places, and storage answers only one of them.
const CACHE_TIME: Duration = Duration::from_secs(1);

/// Last answer of storage.
#[derive(Debug, Default)]
pub struct StorageCheck(Mutex<Option<(Instant, bool)>>);

impl StorageCheck {
    async fn is_ok(&self, check: impl Future<Output = bool>) -> bool {
        let mut last = self.0.lock().await;
        if let Some((at, answer)) = *last
            && at.elapsed() < CACHE_TIME
        {
            return answer;
        }
        let answer = timeout(CHECK_LIMIT, check).await.unwrap_or(false);
        *last = Some((Instant::now(), answer));
        answer
    }
}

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
        && state.storage.is_ok(check).await
    {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}
