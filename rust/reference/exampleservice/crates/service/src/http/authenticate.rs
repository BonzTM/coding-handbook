//! Rejects requests that have no valid caller.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};

use super::{audit, error::ApiError};
use crate::auth::Authenticator;

/// Resolves the caller and stores it for handlers.
pub(crate) async fn require_principal(
    State(authenticator): State<Arc<Authenticator>>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    match authenticator.authenticate(header).await {
        Ok(principal) => {
            request.extensions_mut().insert(principal);
            Ok(next.run(request).await)
        }
        Err(error) => {
            audit::unauthenticated(&request);
            Err(error.into())
        }
    }
}
