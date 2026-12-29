//! HTTP transport: decode, call the service, encode.

mod audit;
mod authenticate;
mod error;
mod head_timer;
mod observe;
mod probes;
mod server;
mod widgets;

use std::sync::Arc;

use axum::{
    Extension, Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use exampleservice_core::{WidgetService, WidgetStore};
pub use server::accept;
use tokio_util::sync::CancellationToken;
use tower_http::{catch_panic::CatchPanicLayer, timeout::TimeoutLayer};

use self::error::ApiError;
use crate::{auth::Authenticator, config::HttpConfig, metrics::Metrics};

/// Dependencies shared by every handler.
#[derive(Debug)]
pub struct AppState<S> {
    /// Widget use cases.
    pub widgets: Arc<WidgetService<S>>,
    /// Caller identification.
    pub authenticator: Arc<Authenticator>,
    /// Request and pool metrics.
    pub metrics: Metrics,
    /// Cancelled when the process starts to drain.
    pub stopping: CancellationToken,
}

// Derived Clone would require `S: Clone`, but only the Arc is cloned.
impl<S> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            widgets: Arc::clone(&self.widgets),
            authenticator: Arc::clone(&self.authenticator),
            metrics: self.metrics.clone(),
            stopping: self.stopping.clone(),
        }
    }
}

/// Builds the application router.
///
/// Layers run from the bottom of the list to the top: each request is
/// observed, rendered on failure, protected from panics, and time-limited
/// before it is authenticated and audited.
pub fn router<S: WidgetStore>(state: AppState<S>, config: &HttpConfig) -> Router {
    let api = Router::new()
        .route(
            "/widgets",
            get(widgets::list::<S>).post(widgets::create::<S>),
        )
        .route("/widgets/{id}", get(widgets::get_one::<S>))
        .route_layer(from_fn(audit::record))
        .route_layer(from_fn_with_state(
            Arc::clone(&state.authenticator),
            authenticate::require_principal,
        ))
        .method_not_allowed_fallback(async || ApiError::from_status(StatusCode::METHOD_NOT_ALLOWED))
        .fallback(async || ApiError::from_status(StatusCode::NOT_FOUND))
        .layer(DefaultBodyLimit::max(config.max_body_bytes.get()))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            config.request_timeout,
        ))
        .layer(CatchPanicLayer::custom(error::from_panic))
        .layer(from_fn(error::render))
        .layer(from_fn_with_state(state.metrics.clone(), observe::request));

    Router::new()
        .route("/livez", get(probes::live))
        .route("/readyz", get(probes::ready::<S>))
        .route("/metrics", get(probes::metrics))
        .layer(Extension(state.metrics.clone()))
        .merge(api)
        .with_state(state)
}
