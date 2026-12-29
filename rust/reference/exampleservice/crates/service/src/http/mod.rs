//! HTTP transport: decode, call the service, encode.

mod audit;
mod authenticate;
mod authorize;
mod body;
mod error;
mod head_timer;
mod observe;
mod openapi;
mod probes;
mod protect;
mod server;
mod widgets;

use std::sync::Arc;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use exampleservice_core::{WidgetService, WidgetStore};
pub use openapi::openapi;
pub use server::accept;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tower_http::{catch_panic::CatchPanicLayer, timeout::TimeoutLayer};

use self::{error::ApiError, observe::Observer};
use crate::{auth::Authenticator, cached_check::CachedCheck, config::HttpConfig, metrics::Metrics};

/// Dependencies shared by every handler.
#[derive(Debug)]
pub struct AppState<S> {
    /// Widget use cases.
    pub widgets: Arc<WidgetService<S>>,
    /// Caller identification.
    pub authenticator: Arc<Authenticator>,
    /// Request metrics.
    pub metrics: Metrics,
    /// Last answer of storage to a readiness check.
    pub storage: Arc<CachedCheck>,
    /// Cancelled when the process starts to drain.
    pub draining: CancellationToken,
}

// Derived Clone would require `S: Clone`, but only the Arc is cloned.
impl<S> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            widgets: Arc::clone(&self.widgets),
            authenticator: Arc::clone(&self.authenticator),
            metrics: self.metrics.clone(),
            storage: Arc::clone(&self.storage),
            draining: self.draining.clone(),
        }
    }
}

/// Builds the application router.
///
/// Layers run from the bottom of the list to the top. Each request is observed
/// first, so an error at any layer has a request id, a log record, and a metric.
pub fn router<S: WidgetStore>(state: AppState<S>, config: &HttpConfig) -> Router {
    let observer = Observer {
        metrics: state.metrics.clone(),
        trusted_proxies: config.trusted_proxies.clone().into(),
    };
    let slots = Arc::new(Semaphore::new(config.max_concurrent_requests.get()));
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
        .method_not_allowed_fallback(wrong_method)
        .fallback(async || ApiError::from_status(StatusCode::NOT_FOUND))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::GATEWAY_TIMEOUT,
            config.request_timeout,
        ))
        .layer(DefaultBodyLimit::max(config.max_body_bytes.get()))
        .layer(from_fn_with_state(slots, protect::overload))
        .layer(CatchPanicLayer::custom(error::from_panic))
        .layer(from_fn(error::render))
        .layer(from_fn_with_state(observer.clone(), observe::request));
    // A probe with another method is a mistake of a client, and not a probe.
    let mistake = Router::new()
        .fallback(wrong_method)
        .layer(from_fn(error::render))
        .layer(from_fn_with_state(observer, observe::request));

    Router::new()
        .route(
            "/livez",
            get(probes::live).fallback_service(mistake.clone()),
        )
        .route("/readyz", get(probes::ready::<S>).fallback_service(mistake))
        .merge(api)
        .layer(from_fn(protect::headers))
        .with_state(state)
}

async fn wrong_method() -> ApiError {
    ApiError::from_status(StatusCode::METHOD_NOT_ALLOWED)
}
