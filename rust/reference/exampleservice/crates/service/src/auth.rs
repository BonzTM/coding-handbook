//! Caller identification from bearer tokens.

use std::{
    collections::HashMap,
    error::Error,
    fmt,
    sync::{Arc, RwLock},
    time::Duration,
};

use anyhow::Context;
use exampleservice_core::{Principal, Role, TenantId};
use jsonwebtoken::{
    Algorithm, DecodingKey, Validation, decode, decode_header,
    jwk::{AlgorithmParameters, EllipticCurve, Jwk, JwkSet},
};
use reqwest::{Client, Url};
use serde::Deserialize;
use tokio::{sync::Mutex, time::Instant};
use tracing::warn;

use crate::config::{AuthConfig, JwksConfig};

// A revoked signing key stays trusted for this long while the issuer answers.
const REFRESH_AFTER: Duration = Duration::from_mins(10);
// While the issuer is down, known keys keep working for this long. This also
// bounds the trust in a key that was revoked during the outage.
const MAX_KEY_AGE: Duration = Duration::from_hours(24);
// Stops tokens with made-up key ids from turning into requests to the issuer.
const MIN_REFRESH_INTERVAL: Duration = Duration::from_secs(30);
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

/// Identifies the caller of each request.
#[derive(Debug)]
pub enum Authenticator {
    /// Every request acts as this principal.
    LocalDev(Principal),
    /// Requests present a token signed by the configured issuer.
    Jwks(Box<JwksVerifier>),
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
    /// Builds the authenticator and loads the issuer's keys.
    ///
    /// # Errors
    ///
    /// Fails when the key set cannot be fetched or holds no usable key.
    pub async fn connect(config: &AuthConfig) -> anyhow::Result<Self> {
        match config {
            AuthConfig::LocalDev => {
                warn!("AUTH_MODE=local-dev accepts every request");
                Ok(Self::LocalDev(Principal {
                    subject: "local-dev".to_owned(),
                    tenant: TenantId::parse("local-dev").context("local tenant")?,
                    roles: vec![Role::Reader, Role::Writer],
                }))
            }
            AuthConfig::Jwks(config) => {
                let verifier = JwksVerifier::connect(config).await?;
                Ok(Self::Jwks(Box::new(verifier)))
            }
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
            Self::Jwks(verifier) => {
                let token = header
                    .and_then(|value| value.strip_prefix("Bearer "))
                    .ok_or_else(|| Unauthenticated::new("no bearer token"))?;
                verifier.verify(token).await
            }
        }
    }
}

/// Verifies tokens against a cached key set.
#[derive(Debug)]
pub struct JwksVerifier {
    source: Arc<KeySource>,
}

/// The issuer's key set and the rules for fetching it again.
struct KeySource {
    http: Client,
    config: JwksConfig,
    cache: RwLock<KeyCache>,
    last_attempt: Arc<Mutex<Instant>>,
}

struct KeyCache {
    keys: HashMap<String, Arc<VerificationKey>>,
    fetched_at: Instant,
}

/// Key bound to one algorithm, so a token cannot choose how it is checked.
struct VerificationKey {
    key: DecodingKey,
    validation: Validation,
}

#[derive(Debug, Deserialize)]
struct Claims {
    sub: String,
    tenant_id: String,
    #[serde(default)]
    roles: Vec<String>,
}

impl JwksVerifier {
    async fn connect(config: &JwksConfig) -> anyhow::Result<Self> {
        let http = Client::builder()
            .timeout(FETCH_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .context("build the JWKS client")?;
        let keys = fetch_keys(&http, config)
            .await
            .with_context(|| format!("load signing keys from {}", config.url))?;
        let now = Instant::now();
        let source = KeySource {
            http,
            config: config.clone(),
            cache: RwLock::new(KeyCache {
                keys,
                fetched_at: now,
            }),
            last_attempt: Arc::new(Mutex::new(now)),
        };
        Ok(Self {
            source: Arc::new(source),
        })
    }

    async fn verify(&self, token: &str) -> Result<Principal, Unauthenticated> {
        let key_id = decode_header(token)?
            .kid
            .ok_or_else(|| Unauthenticated::new("token has no key id"))?;
        let key = self.source.key(&key_id).await?;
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

impl KeySource {
    async fn key(self: &Arc<Self>, id: &str) -> Result<Arc<VerificationKey>, Unauthenticated> {
        if let Some(key) = self.cached(id, REFRESH_AFTER) {
            return Ok(key);
        }
        self.refresh().await;
        // A failed refresh keeps the old keys, so a short issuer outage does
        // not reject callers whose keys are already known.
        self.cached(id, MAX_KEY_AGE)
            .ok_or_else(|| Unauthenticated::new("token was signed by an unknown key"))
    }

    fn cached(&self, id: &str, max_age: Duration) -> Option<Arc<VerificationKey>> {
        let cache = self
            .cache
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (cache.fetched_at.elapsed() <= max_age)
            .then(|| cache.keys.get(id).map(Arc::clone))
            .flatten()
    }

    async fn refresh(self: &Arc<Self>) {
        // Concurrent callers wait here, then see the first caller's attempt.
        let mut last_attempt = Arc::clone(&self.last_attempt).lock_owned().await;
        if last_attempt.elapsed() < MIN_REFRESH_INTERVAL {
            return;
        }
        *last_attempt = Instant::now();
        // The fetch has its own task. A caller that disconnects would otherwise
        // abort it after using up the interval, and new keys would stay unknown.
        let source = Arc::clone(self);
        let fetch = tokio::spawn(async move {
            source.fetch().await;
            drop(last_attempt);
        });
        if let Err(error) = fetch.await {
            warn!(%error, "signing key refresh panicked");
        }
    }

    async fn fetch(&self) {
        match fetch_keys(&self.http, &self.config).await {
            Ok(keys) => {
                let mut cache = self
                    .cache
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *cache = KeyCache {
                    keys,
                    fetched_at: Instant::now(),
                };
            }
            Err(error) => warn!(error = %format!("{error:#}"), "signing key refresh failed"),
        }
    }
}

impl fmt::Debug for KeySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeySource")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

async fn fetch_keys(
    http: &Client,
    config: &JwksConfig,
) -> anyhow::Result<HashMap<String, Arc<VerificationKey>>> {
    let response = http.get(Url::clone(&config.url)).send().await?;
    let set: JwkSet = response.error_for_status()?.json().await?;
    let keys: HashMap<_, _> = set
        .keys
        .iter()
        .filter_map(|jwk| verification_key(jwk, config))
        .collect();
    anyhow::ensure!(!keys.is_empty(), "the key set has no usable signing key");
    Ok(keys)
}

/// Returns `None` for keys this service does not support, so one new key type
/// in the set does not reject the others.
fn verification_key(jwk: &Jwk, config: &JwksConfig) -> Option<(String, Arc<VerificationKey>)> {
    let id = jwk.common.key_id.clone()?;
    let mut validation = Validation::new(signing_algorithm(jwk)?);
    validation.set_issuer(&[&config.issuer]);
    validation.set_audience(&[&config.audience]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    validation.validate_nbf = true;
    let key = DecodingKey::from_jwk(jwk).ok()?;
    Some((id, Arc::new(VerificationKey { key, validation })))
}

/// Picks the algorithm from the key, never from the token.
fn signing_algorithm(jwk: &Jwk) -> Option<Algorithm> {
    match &jwk.algorithm {
        AlgorithmParameters::RSA(_) => Some(Algorithm::RS256),
        AlgorithmParameters::EllipticCurve(key) => match key.curve {
            EllipticCurve::P256 => Some(Algorithm::ES256),
            EllipticCurve::P384 => Some(Algorithm::ES384),
            _ => None,
        },
        AlgorithmParameters::OctetKeyPair(_) => Some(Algorithm::EdDSA),
        _ => None,
    }
}
