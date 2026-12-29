//! Rejects calls that have no valid caller.

use anyhow::Context;
use examplegrpc_core::{Principal, Role, TenantId};
use secrecy::{ExposeSecret, SecretString};
use subtle::ConstantTimeEq;
use tonic::{Request, Status, service::Interceptor};
use tracing::warn;

use crate::config::AuthConfig;

/// Resolves the caller and stores it for the service methods.
///
/// One shared token identifies one internal client. To identify end users,
/// verify JSON Web Tokens as `exampleservice` does in `auth.rs`.
#[derive(Debug, Clone)]
pub(super) struct Authenticate {
    token: Option<SecretString>,
    principal: Principal,
}

impl Authenticate {
    pub(super) fn new(config: &AuthConfig) -> anyhow::Result<Self> {
        let (subject, token) = match config {
            AuthConfig::Token(token) => ("internal-client", Some(token.clone())),
            AuthConfig::LocalDev => {
                warn!("AUTH_MODE=local-dev accepts every call");
                ("local-dev", None)
            }
        };
        Ok(Self {
            token,
            principal: Principal {
                subject: subject.to_owned(),
                tenant: TenantId::parse("default").context("default tenant")?,
                roles: vec![Role::Reader, Role::Writer],
            },
        })
    }

    fn accepts(&self, request: &Request<()>) -> bool {
        let Some(expected) = &self.token else {
            return true;
        };
        let presented = request
            .metadata()
            .get("authorization")
            .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "));
        // Comparing in constant time keeps response times from leaking the token.
        presented.is_some_and(|token| token.ct_eq(expected.expose_secret().as_bytes()).into())
    }
}

impl Interceptor for Authenticate {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        if !self.accepts(&request) {
            return Err(Status::unauthenticated("a valid bearer token is required"));
        }
        request.extensions_mut().insert(self.principal.clone());
        Ok(request)
    }
}
