//! A token issuer with a key set on loopback.

use std::{sync::Arc, time::Duration};

use axum::{Json, Router, routing::get};
use exampleservice::{
    auth::KeyRefresher,
    config::{KeySource, TokenConfig},
};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, encode, get_current_timestamp,
    jwk::{Jwk, JwkSet, PublicKeyUse},
};
use rcgen::{KeyPair, PKCS_ECDSA_P256_SHA256};
use serde_json::{Value, json};
use tokio::{
    net::TcpListener,
    sync::{Mutex, Notify},
};
use tokio_util::sync::CancellationToken;

pub(crate) const PATIENCE: Duration = Duration::from_secs(10);
pub(crate) const ISSUER: &str = "https://issuer.test";
const AUDIENCE: &str = "widgets";

/// Key set served over loopback. Holding the lock stalls the response.
#[derive(Debug)]
pub(crate) struct KeySet {
    pub(crate) keys: Mutex<Vec<Jwk>>,
    pub(crate) requested: Notify,
}

/// Issuer whose first key is `k1`.
pub(crate) struct Issuer {
    pub(crate) key: EncodingKey,
    pub(crate) published: Arc<KeySet>,
    pub(crate) config: TokenConfig,
}

/// Creates a key pair. The second value is the published half.
pub(crate) fn signing_key(id: &str) -> (EncodingKey, Jwk) {
    let pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let public = DecodingKey::from_ec_pem(pair.public_key_pem().as_bytes()).unwrap();
    let mut jwk = Jwk::from_decoding_key(&public, Some(Algorithm::ES256)).unwrap();
    jwk.common.key_id = Some(id.to_owned());
    jwk.common.public_key_use = Some(PublicKeyUse::Signature);
    let private = EncodingKey::from_ec_der(pair.serialized_der());
    (private, jwk)
}

/// Signs claims with the header of an access token.
pub(crate) fn sign(key: &EncodingKey, key_id: Option<&str>, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.typ = Some("at+jwt".to_owned());
    header.kid = key_id.map(str::to_owned);
    encode(&header, claims, key).unwrap()
}

/// Starts the refresh task, which ends with the test.
pub(crate) fn refresh(refresher: Option<KeyRefresher>) {
    tokio::spawn(refresher.unwrap().run(CancellationToken::new()));
}

impl Issuer {
    pub(crate) async fn start() -> Self {
        let (key, jwk) = signing_key("k1");
        let published = Arc::new(KeySet {
            keys: Mutex::new(vec![jwk]),
            requested: Notify::new(),
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::clone(&published);
        let answer = async move || {
            state.requested.notify_one();
            let keys = state.keys.lock().await.clone();
            Json(JwkSet { keys })
        };
        let document = json!({ "issuer": ISSUER, "jwks_uri": format!("http://{addr}/keys") });
        let app = Router::new()
            .route("/keys", get(answer))
            .route("/discovery", get(async move || Json(document)));
        tokio::spawn(async move { axum::serve(listener, app).await });
        let discovery = format!("http://{addr}/discovery").parse().unwrap();
        Self {
            key,
            published,
            config: TokenConfig {
                issuer: ISSUER.to_owned(),
                audience: AUDIENCE.to_owned(),
                keys: KeySource::Discovery(discovery),
                plaintext: true,
            },
        }
    }

    /// Claims of a caller that can read.
    pub(crate) fn claims() -> Value {
        json!({
            "iss": ISSUER,
            "aud": AUDIENCE,
            "sub": "user-1",
            "tenant_id": "t1",
            "roles": ["widgets.reader", "unknown.role"],
            "exp": get_current_timestamp() + 300,
        })
    }

    pub(crate) fn token(&self, claims: &Value) -> String {
        sign(&self.key, Some("k1"), claims)
    }
}
