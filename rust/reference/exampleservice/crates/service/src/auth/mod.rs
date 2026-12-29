//! Caller identification from bearer tokens.

mod keys;

use anyhow::Context;
use exampleservice_core::{Principal, Role, TenantId};
use jsonwebtoken::{decode, decode_header, errors::ErrorKind};
use serde::Deserialize;
use tracing::warn;

pub use self::keys::KeyRefresher;
use self::keys::{KeySet, key_set};
use crate::config::AuthConfig;

/// Identifies the caller of each request.
#[derive(Debug)]
pub enum Authenticator {
    /// Every request acts as this principal.
    Disabled(Principal),
    /// Requests present a token signed by the configured issuer.
    Tokens(TokenVerifier),
}

/// The request did not carry a valid token. The reason is for the log only.
///
/// The text of a parser error can quote the token, so the reason is one of a
/// few fixed texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Unauthenticated(&'static str);

impl From<jsonwebtoken::errors::Error> for Unauthenticated {
    fn from(error: jsonwebtoken::errors::Error) -> Self {
        Self(match error.kind() {
            ErrorKind::ExpiredSignature => "token has expired",
            ErrorKind::ImmatureSignature => "token is not valid yet",
            ErrorKind::InvalidAlgorithm => "token has another algorithm than its key",
            ErrorKind::InvalidAudience => "token is for another audience",
            ErrorKind::InvalidIssuer => "token is from another issuer",
            ErrorKind::InvalidSignature => "token has a wrong signature",
            ErrorKind::MissingRequiredClaim(_) => "token lacks a required claim",
            _ => "token is malformed",
        })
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
            AuthConfig::Disabled => {
                warn!("AUTH_ENABLED=false accepts every request");
                let principal = Principal {
                    subject: "local-dev".to_owned(),
                    tenant: TenantId::parse("local-dev").context("local tenant")?,
                    roles: vec![Role::Reader, Role::Writer],
                };
                Ok((Self::Disabled(principal), None))
            }
            AuthConfig::Tokens(config) => {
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
            Self::Disabled(_) => true,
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
            Self::Disabled(principal) => Ok(principal.clone()),
            Self::Tokens(verifier) => {
                let token = header.and_then(bearer);
                let token = token.ok_or(Unauthenticated("no bearer token"))?;
                verifier.verify(token).await
            }
        }
    }
}

/// Splits off the scheme, which has no case in RFC 9110.
fn bearer(header: &str) -> Option<&str> {
    let (scheme, token) = header.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(token)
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
        let header = decode_header(token)?;
        // An ID token can have the same issuer and audience. Only the type tells
        // the two apart.
        if !matches!(header.typ.as_deref(), Some("at+jwt" | "application/at+jwt")) {
            return Err(Unauthenticated("token is not an access token"));
        }
        let key_id = header.kid;
        let key_id = key_id.ok_or(Unauthenticated("token has no key id"))?;
        let key = self.keys.find(&key_id).await;
        let key = key.ok_or(Unauthenticated("token was signed by an unknown key"))?;
        let claims: Claims = decode(token, &key.key, &key.validation)?.claims;
        if claims.sub.is_empty() {
            return Err(Unauthenticated("token has an empty sub"));
        }
        Ok(Principal {
            tenant: TenantId::parse(&claims.tenant_id)
                .ok_or(Unauthenticated("token has an empty tenant_id"))?,
            subject: claims.sub,
            roles: claims
                .roles
                .iter()
                .filter_map(|name| Role::parse(name))
                .collect(),
        })
    }
}
