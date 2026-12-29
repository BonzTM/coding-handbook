//! HTTP listener for the probes of the platform.

use anyhow::Context;
use axum::{Router, http::StatusCode, routing::get};
use tokio::net::TcpListener;

/// Serves `/livez` and `/readyz` until the task is dropped.
///
/// `/livez` must answer until the last work is finished. The platform would
/// otherwise kill a process that drains. Only the platform reaches this port,
/// so plain `axum::serve` is enough.
pub(crate) async fn serve<F>(
    listener: TcpListener,
    is_ready: impl Fn() -> F + Clone + Send + Sync + 'static,
) -> anyhow::Result<()>
where
    F: Future<Output = bool> + Send + 'static,
{
    let ready = async move || {
        if is_ready().await {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        }
    };
    let app = Router::new()
        .route("/livez", get(async || StatusCode::OK))
        .route("/readyz", get(ready));
    axum::serve(listener, app).await.context("serve probes")
}
