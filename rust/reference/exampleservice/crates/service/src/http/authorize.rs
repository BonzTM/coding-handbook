//! The role that a route demands.
//!
//! A handler gets its caller only from one of these extractors, so a route
//! cannot forget the check. Write it before every other argument that reads the
//! request. Extractors run in that order, and a caller without the role then
//! does not learn whether its request is valid. The use case checks the role
//! again, because another transport can call it.

use axum::{
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
};
use exampleservice_core::{Principal, Role};

use super::error::ApiError;

/// A caller with the role `widgets.reader`.
#[derive(Debug)]
pub(crate) struct Reader(pub(crate) Principal);

/// A caller with the role `widgets.writer`.
#[derive(Debug)]
pub(crate) struct Writer(pub(crate) Principal);

impl<S: Sync> FromRequestParts<S> for Reader {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        permitted(parts, Role::Reader).map(Self)
    }
}

impl<S: Sync> FromRequestParts<S> for Writer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, ApiError> {
        permitted(parts, Role::Writer).map(Self)
    }
}

/// Takes the caller out of the request, so no later argument finds it. Fails
/// closed if the authentication layer is ever removed.
fn permitted(parts: &mut Parts, role: Role) -> Result<Principal, ApiError> {
    let caller = parts.extensions.remove::<Principal>();
    let caller = caller.ok_or_else(|| ApiError::from_status(StatusCode::UNAUTHORIZED))?;
    caller.require(role)?;
    Ok(caller)
}
