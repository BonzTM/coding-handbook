//! Rejects calls that have no valid caller.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};
use tonic::Status;
use tracing::info;

use super::audit;
use crate::auth::Authenticator;

/// Services that a load balancer or a developer calls without a token.
const PUBLIC: [&str; 3] = [
    "/grpc.health.v1.Health/",
    "/grpc.reflection.v1.ServerReflection/",
    "/grpc.reflection.v1alpha.ServerReflection/",
];

/// Resolves the caller and stores it for the service methods.
///
/// The layer covers every path that is not public, so a new service needs a
/// token by default. An interceptor cannot do this, because it cannot wait for
/// a signing key.
pub(super) async fn require_principal(
    State(authenticator): State<Arc<Authenticator>>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if PUBLIC.iter().any(|service| path.starts_with(service)) {
        return next.run(request).await;
    }
    let header = request.headers().get(AUTHORIZATION);
    let header = header.and_then(|value| value.to_str().ok());
    match authenticator.authenticate(header).await {
        Ok(principal) => {
            request.extensions_mut().insert(principal);
            next.run(request).await
        }
        Err(error) => {
            audit::unauthenticated(&request);
            info!(error = &error as &dyn std::error::Error, "call rejected");
            Status::unauthenticated("a valid bearer token is required").into_http()
        }
    }
}
