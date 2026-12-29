//! The issuer's signing keys, refreshed in the background.
//!
//! One task owns every fetch. A request with a known key never waits for the
//! issuer, so an issuer that hangs cannot stall the service. A request that is
//! dropped cannot abort a fetch.

use std::{collections::HashMap, error::Error, fmt, sync::Arc, time::Duration};

use anyhow::{Context, ensure};
use jsonwebtoken::{
    Algorithm, DecodingKey, Validation,
    jwk::{AlgorithmParameters, EllipticCurve, Jwk, JwkSet, PublicKeyUse},
};
use reqwest::{Client, Url, redirect::Policy};
use serde::{Deserialize, de::DeserializeOwned};
use tokio::{
    sync::{Notify, watch},
    time::{Instant, sleep, timeout},
};
use tokio_util::sync::CancellationToken;
use tracing::warn;

use crate::config::{KeySource, TokenConfig, trusted};

// A withdrawn key stops working after this time while the issuer answers.
const REFRESH_EVERY: Duration = Duration::from_hours(1);
// While the issuer is down, known keys keep working for this long.
const MAX_KEY_AGE: Duration = Duration::from_hours(24);
// Stops tokens with made-up key ids from turning into requests to the issuer.
const MIN_REFRESH_INTERVAL: Duration = Duration::from_mins(1);
// The service is not ready without keys, so the first load repeats sooner.
const FIRST_LOAD_RETRY: Duration = Duration::from_secs(2);
const FETCH_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_DOCUMENT_BYTES: usize = 256 * 1024;

/// Key bound to one algorithm, so a token cannot choose how it is checked.
pub(super) struct VerificationKey {
    pub(super) key: DecodingKey,
    pub(super) validation: Validation,
}

#[derive(Default)]
struct Keys {
    by_id: HashMap<String, Arc<VerificationKey>>,
    fetched_at: Option<Instant>,
    attempted_at: Option<Instant>,
}

impl Keys {
    fn usable(&self) -> bool {
        self.fetched_at.is_some_and(|at| at.elapsed() < MAX_KEY_AGE)
    }

    fn tried_lately(&self) -> bool {
        self.attempted_at
            .is_some_and(|at| at.elapsed() < MIN_REFRESH_INTERVAL)
    }
}

/// Read access to the current keys.
#[derive(Clone)]
pub(super) struct KeySet {
    keys: watch::Receiver<Keys>,
    wanted: Arc<Notify>,
}

impl KeySet {
    /// Reports whether any token can be checked.
    pub(super) fn is_loaded(&self) -> bool {
        self.keys.borrow().usable()
    }

    /// Returns the key with this id. Only an unknown id waits for a refresh,
    /// and at most one refresh starts per minute.
    pub(super) async fn find(&self, id: &str) -> Option<Arc<VerificationKey>> {
        if let Some(key) = self.known(id) {
            return Some(key);
        }
        let mut keys = self.keys.clone();
        if keys.borrow_and_update().tried_lately() {
            return None;
        }
        self.wanted.notify_one();
        // The refresh always reports within its own limit.
        timeout(FETCH_TIMEOUT * 2, keys.changed())
            .await
            .ok()?
            .ok()?;
        self.known(id)
    }

    fn known(&self, id: &str) -> Option<Arc<VerificationKey>> {
        let keys = self.keys.borrow();
        keys.usable().then(|| keys.by_id.get(id).cloned()).flatten()
    }
}

impl fmt::Debug for KeySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loaded = self.is_loaded();
        f.debug_struct("KeySet").field("loaded", &loaded).finish()
    }
}

/// The task that keeps the signing keys current. Run it until the process stops.
pub struct KeyRefresher {
    http: Client,
    config: TokenConfig,
    keys: watch::Sender<Keys>,
    wanted: Arc<Notify>,
}

impl fmt::Debug for KeyRefresher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyRefresher")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// Creates an empty key set and the task that fills it.
pub(super) fn key_set(config: TokenConfig) -> anyhow::Result<(KeySet, KeyRefresher)> {
    let http = Client::builder()
        .redirect(Policy::none())
        .build()
        .context("build the JWKS client")?;
    let (keys, current) = watch::channel(Keys::default());
    let wanted = Arc::new(Notify::new());
    let set = KeySet {
        keys: current,
        wanted: Arc::clone(&wanted),
    };
    let refresher = KeyRefresher {
        http,
        config,
        keys,
        wanted,
    };
    Ok((set, refresher))
}

impl KeyRefresher {
    /// Loads the keys at once, then every hour and on demand, until `stop` is
    /// cancelled.
    pub async fn run(self, stop: CancellationToken) {
        while let Some(refreshed) = stop.run_until_cancelled(self.refresh()).await {
            let wait = match refreshed {
                Ok(()) => REFRESH_EVERY,
                Err(error) => {
                    warn!(
                        error_type = "network",
                        error = error.as_ref() as &dyn Error,
                        "cannot refresh the signing keys"
                    );
                    if self.keys.borrow().usable() {
                        MIN_REFRESH_INTERVAL
                    } else {
                        FIRST_LOAD_RETRY
                    }
                }
            };
            if stop.run_until_cancelled(self.pause(wait)).await.is_none() {
                return;
            }
        }
    }

    async fn pause(&self, wait: Duration) {
        tokio::select! {
            () = sleep(wait) => {}
            () = self.asked() => {}
        }
    }

    /// Returns when a request needs a key that the last refresh did not bring.
    async fn asked(&self) {
        loop {
            self.wanted.notified().await;
            if !self.keys.borrow().tried_lately() {
                return;
            }
        }
    }

    /// Fetches the keys. A failure keeps the old ones.
    async fn refresh(&self) -> anyhow::Result<()> {
        // One limit for both documents.
        let fetched = timeout(FETCH_TIMEOUT, self.fetch()).await;
        let fetched = fetched
            .context("the issuer did not answer in time")
            .flatten();
        self.keys.send_modify(|keys| {
            let now = Some(Instant::now());
            keys.attempted_at = now;
            if let Ok(by_id) = &fetched {
                keys.by_id.clone_from(by_id);
                keys.fetched_at = now;
            }
        });
        fetched.map(|_| ())
    }

    async fn fetch(&self) -> anyhow::Result<HashMap<String, Arc<VerificationKey>>> {
        let url = match &self.config.keys {
            KeySource::KeySet(url) => url.clone(),
            KeySource::Discovery(url) => self.discover(url.clone()).await?,
        };
        let set: JwkSet = self.read(url).await?;
        let keys: HashMap<_, _> = set
            .keys
            .iter()
            .filter_map(|jwk| verification_key(jwk, &self.config))
            .collect();
        ensure!(!keys.is_empty(), "the key set has no usable signing key");
        Ok(keys)
    }

    async fn discover(&self, url: Url) -> anyhow::Result<Url> {
        let document: Discovery = self.read(url).await?;
        ensure!(
            document.issuer == self.config.issuer,
            "the discovery document names another issuer"
        );
        let url = Url::parse(&document.jwks_uri).context("jwks_uri is not a URL")?;
        trusted("jwks_uri", url, self.config.plaintext)
    }

    /// Reads a small JSON document. The limit stops a broken server from
    /// filling memory.
    async fn read<T: DeserializeOwned>(&self, url: Url) -> anyhow::Result<T> {
        let mut response = self.http.get(url).send().await?.error_for_status()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                body.len() + chunk.len() <= MAX_DOCUMENT_BYTES,
                "the document exceeds {MAX_DOCUMENT_BYTES} bytes"
            );
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).context("decode the document")
    }
}

/// The part of the discovery document that this service needs.
#[derive(Debug, Deserialize)]
struct Discovery {
    issuer: String,
    jwks_uri: String,
}

/// Returns `None` for keys this service does not support, so one new key type
/// in the set does not reject the others.
fn verification_key(jwk: &Jwk, config: &TokenConfig) -> Option<(String, Arc<VerificationKey>)> {
    let id = jwk.common.key_id.clone()?;
    if !matches!(
        jwk.common.public_key_use,
        None | Some(PublicKeyUse::Signature)
    ) {
        return None;
    }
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
        AlgorithmParameters::EllipticCurve(key) if key.curve == EllipticCurve::P256 => {
            Some(Algorithm::ES256)
        }
        _ => None,
    }
}
