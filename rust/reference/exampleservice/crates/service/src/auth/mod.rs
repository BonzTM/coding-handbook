//! Caller identification from bearer tokens.

mod keys;

use std::error::Error;

use anyhow::Context;
use exampleservice_core::{Principal, Role, TenantId};
use jsonwebtoken::{decode, decode_header};
use serde::Deserialize;
use tracing::warn;

pub use self::keys::KeyRefresher;
use self::keys::{KeySet, key_set};
use crate::config::AuthConfig;

/// Identifies the caller of each request.
#[derive(Debug)]
pub enum Authenticator {
    /// Every request acts as this principal.
    LocalDev(Principal),
    /// Requests present a token signed by the configured issuer.
    Tokens(TokenVerifier),
}

/// The request did not carry a valid token. The source is for the log only.
#[derive(Debug, thiserror::Error)]
#[error("authentication failed")]
pub struct Unauthenticated(#[source] Box<dyn Error + Send + Sync>);

impl Unauthenticated {
    fn new(reason: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self(reason.into())
    }
}

impl From<jsonwebtoken::errors::Error> for Unauthenticated {
    fn from(error: jsonwebtoken::errors::Error) -> Self {
        Self::new(error)
    }
}

impl Authenticator {
    /// Builds the authenticator, and the task that keeps its keys current.
    ///
    /// # Errors
    ///
    /// Fails when the HTTP client for the key set cannot be built.
    pub fn new(config: &AuthConfig) -> anyhow::Result<(Self, Option<KeyRefresher>)> {
        match config {
            AuthConfig::LocalDev => {
                warn!("AUTH_MODE=local-dev accepts every request");
                let principal = Principal {
                    subject: "local-dev".to_owned(),
                    tenant: TenantId::parse("local-dev").context("local tenant")?,
                    roles: vec![Role::Reader, Role::Writer],
                };
                Ok((Self::LocalDev(principal), None))
            }
            AuthConfig::Jwks(config) => {
                let (keys, refresher) = key_set(config.clone())?;
                Ok((Self::Tokens(TokenVerifier { keys }), Some(refresher)))
            }
        }
    }

    /// Reports whether callers can be identified. Without keys, every token
    /// would be rejected.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        match self {
            Self::LocalDev(_) => true,
            Self::Tokens(verifier) => verifier.keys.is_loaded(),
        }
    }

    /// Resolves the caller from the `Authorization` header value.
    ///
    /// # Errors
    ///
    /// Fails when a token is required and is missing or invalid.
    pub async fn authenticate(&self, header: Option<&str>) -> Result<Principal, Unauthenticated> {
        match self {
            Self::LocalDev(principal) => Ok(principal.clone()),
            Self::Tokens(verifier) => {
                let token = header
                    .and_then(|value| value.strip_prefix("Bearer "))
                    .ok_or_else(|| Unauthenticated::new("no bearer token"))?;
                verifier.verify(token).await
            }
        }
    }
}

/// Verifies tokens against the issuer's current keys.
#[derive(Debug)]
pub struct TokenVerifier {
    keys: KeySet,
}

#[derive(Debug, Deserialize)]
struct Claims {
    sub: String,
    tenant_id: String,
    #[serde(default)]
    roles: Vec<String>,
}

impl TokenVerifier {
    async fn verify(&self, token: &str) -> Result<Principal, Unauthenticated> {
        let key_id = decode_header(token)?
            .kid
            .ok_or_else(|| Unauthenticated::new("token has no key id"))?;
        let key = self.keys.find(&key_id).await;
        let key = key.ok_or_else(|| Unauthenticated::new("token was signed by an unknown key"))?;
        let claims: Claims = decode(token, &key.key, &key.validation)?.claims;
        Ok(Principal {
            tenant: TenantId::parse(&claims.tenant_id)
                .ok_or_else(|| Unauthenticated::new("token has an empty tenant_id"))?,
            subject: claims.sub,
            roles: claims
                .roles
                .iter()
                .filter_map(|name| Role::parse(name))
                .collect(),
        })
    }
}
