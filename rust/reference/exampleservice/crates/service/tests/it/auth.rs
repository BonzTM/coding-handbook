//! Token verification against a local key set.

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use exampleservice::{
    auth::{Authenticator, KeyRefresher},
    config::{AuthConfig, JwksConfig},
};
use exampleservice_core::MemoryStore;
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, encode, get_current_timestamp,
    jwk::{Jwk, JwkSet},
};
use rcgen::{KeyPair, PKCS_ECDSA_P256_SHA256};
use serde_json::{Value, json};
use tokio::{
    net::TcpListener,
    sync::{Mutex, Notify},
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::support::App;

const PATIENCE: Duration = Duration::from_secs(10);

/// Key set served over loopback. Holding the lock stalls the response.
#[derive(Debug)]
struct KeySet {
    keys: Mutex<Vec<Jwk>>,
    requested: Notify,
}

/// Token issuer and a service that trusts it.
struct Issuer {
    key: EncodingKey,
    published: Arc<KeySet>,
    app: Arc<App>,
}

/// Starts the refresh task, which ends with the test.
fn refresh(refresher: Option<KeyRefresher>) {
    tokio::spawn(refresher.unwrap().run(CancellationToken::new()));
}

/// Waits until the service has loaded the published keys.
async fn ready(app: &App) {
    let poll = async {
        while app.get("/readyz").await.status != StatusCode::OK {
            tokio::task::yield_now().await;
        }
    };
    timeout(PATIENCE, poll).await.unwrap();
}

fn signing_key(id: &str) -> (EncodingKey, Jwk) {
    let pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let public = DecodingKey::from_ec_pem(pair.public_key_pem().as_bytes()).unwrap();
    let mut jwk = Jwk::from_decoding_key(&public, Some(Algorithm::ES256)).unwrap();
    jwk.common.key_id = Some(id.to_owned());
    let private = EncodingKey::from_ec_der(pair.serialized_der());
    (private, jwk)
}

async fn serve_keys(keys: Vec<Jwk>) -> (Arc<KeySet>, JwksConfig) {
    let published = Arc::new(KeySet {
        keys: Mutex::new(keys),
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
    let app = Router::new().route("/keys", get(answer));
    tokio::spawn(async move { axum::serve(listener, app).await });
    let config = JwksConfig {
        issuer: "https://issuer.test".to_owned(),
        audience: "widgets".to_owned(),
        url: format!("http://{addr}/keys").parse().unwrap(),
    };
    (published, config)
}

/// Moves the service's clock. Timers that are not due keep running normally.
async fn advance(by: Duration) {
    tokio::time::pause();
    tokio::time::advance(by).await;
    tokio::time::resume();
}

impl Issuer {
    async fn start() -> Self {
        let (key, jwk) = signing_key("k1");
        let (published, config) = serve_keys(vec![jwk]).await;
        let (verifier, refresher) = Authenticator::new(&AuthConfig::Jwks(config)).unwrap();
        let app = Arc::new(App::new(MemoryStore::default(), verifier));
        assert_eq!(
            app.get("/readyz").await.status,
            StatusCode::SERVICE_UNAVAILABLE
        );
        refresh(refresher);
        ready(&app).await;
        // Consume the signal of the first fetch.
        published.requested.notified().await;
        Self {
            key,
            published,
            app,
        }
    }

    fn claims() -> Value {
        json!({
            "iss": "https://issuer.test",
            "aud": "widgets",
            "sub": "user-1",
            "tenant_id": "t1",
            "roles": ["widgets.reader", "unknown.role"],
            "exp": get_current_timestamp() + 300,
        })
    }

    fn token(&self, claims: &Value) -> String {
        sign(&self.key, Some("k1"), claims)
    }

    async fn list(&self, token: &str) -> StatusCode {
        self.app.send(list_request(token)).await.status
    }
}

fn list_request(token: &str) -> Request<Body> {
    Request::get("/widgets")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
}

fn sign(key: &EncodingKey, key_id: Option<&str>, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.kid = key_id.map(str::to_owned);
    encode(&header, claims, key).unwrap()
}

fn with(name: &str, value: Value) -> Value {
    let mut claims = Issuer::claims();
    claims[name] = value;
    claims
}

fn without(name: &str) -> Value {
    let mut claims = Issuer::claims();
    claims.as_object_mut().unwrap().remove(name);
    claims
}

#[tokio::test]
async fn valid_token_is_accepted_and_scoped_to_its_roles() {
    let issuer = Issuer::start().await;
    let token = issuer.token(&Issuer::claims());
    assert_eq!(issuer.list(&token).await, StatusCode::OK);

    let mut write = crate::support::create_request("k1", r#"{"id":"w1","name":"One"}"#);
    let bearer = format!("Bearer {token}").parse().unwrap();
    write.headers_mut().insert("authorization", bearer);
    let reply = issuer.app.send(write).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.json()["code"], "forbidden");
}

#[tokio::test]
async fn tokens_that_fail_any_claim_check_are_rejected() {
    let issuer = Issuer::start().await;
    let now = get_current_timestamp();
    let cases = [
        ("wrong issuer", with("iss", json!("https://other.test"))),
        ("wrong audience", with("aud", json!("other"))),
        ("expired", with("exp", json!(now - 300))),
        ("not yet valid", with("nbf", json!(now + 300))),
        ("empty tenant", with("tenant_id", json!(""))),
        ("no expiry", without("exp")),
        ("no issuer", without("iss")),
        ("no audience", without("aud")),
        ("no subject", without("sub")),
        ("no tenant", without("tenant_id")),
    ];
    for (name, claims) in cases {
        let status = issuer.list(&issuer.token(&claims)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name}");
    }
}

#[tokio::test]
async fn tokens_with_a_bad_signature_or_key_are_rejected() {
    let issuer = Issuer::start().await;
    let claims = Issuer::claims();
    let forged = sign(&signing_key("k1").0, Some("k1"), &claims);
    let unknown_key = sign(&issuer.key, Some("k2"), &claims);
    let no_key_id = sign(&issuer.key, None, &claims);
    let secret = EncodingKey::from_secret(b"guess").unwrap();
    let mut header = Header::new(Algorithm::HS256);
    header.kid = Some("k1".to_owned());
    let other_algorithm = encode(&header, &claims, &secret).unwrap();

    for token in [&forged, &unknown_key, &no_key_id, &other_algorithm, "x"] {
        assert_eq!(
            issuer.list(token).await,
            StatusCode::UNAUTHORIZED,
            "{token}"
        );
    }
}

#[tokio::test]
async fn rejection_body_does_not_name_the_failed_check() {
    let issuer = Issuer::start().await;
    let reply = issuer.app.get("/widgets").await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.headers["www-authenticate"], "Bearer");
    assert_eq!(reply.json()["message"], "a valid bearer token is required");
}

#[tokio::test]
async fn a_rotated_key_is_found_after_the_refresh_interval() {
    let issuer = Issuer::start().await;
    let (key, jwk) = signing_key("k2");
    issuer.published.keys.lock().await.push(jwk);
    let token = sign(&key, Some("k2"), &Issuer::claims());

    assert_eq!(issuer.list(&token).await, StatusCode::UNAUTHORIZED);
    advance(Duration::from_secs(61)).await;
    assert_eq!(issuer.list(&token).await, StatusCode::OK);
}

#[tokio::test]
async fn a_client_that_disconnects_does_not_abort_a_key_refresh() {
    let issuer = Issuer::start().await;
    let (key, jwk) = signing_key("k2");
    advance(Duration::from_secs(61)).await;

    // The key set stalls while an unknown key id triggers a refresh.
    let mut keys = issuer.published.keys.lock().await;
    let unknown = sign(&issuer.key, Some("unknown"), &Issuer::claims());
    let app = Arc::clone(&issuer.app);
    let request = tokio::spawn(async move { app.send(list_request(&unknown)).await.status });
    let requested = issuer.published.requested.notified();
    timeout(PATIENCE, requested).await.unwrap();
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    keys.push(jwk);
    drop(keys);

    let token = sign(&key, Some("k2"), &Issuer::claims());
    assert_eq!(issuer.list(&token).await, StatusCode::OK);
}

#[tokio::test]
async fn an_issuer_that_hangs_does_not_delay_known_keys() {
    let issuer = Issuer::start().await;
    let token = issuer.token(&Issuer::claims());
    // The hourly refresh starts and never gets an answer.
    let stalled = issuer.published.keys.lock().await;
    advance(Duration::from_mins(61)).await;
    let requested = issuer.published.requested.notified();
    timeout(PATIENCE, requested).await.unwrap();

    let answer = timeout(Duration::from_secs(1), issuer.list(&token)).await;
    assert_eq!(answer.unwrap(), StatusCode::OK);
    drop(stalled);
}

#[tokio::test]
async fn a_withdrawn_key_stops_working_after_the_hourly_refresh() {
    let issuer = Issuer::start().await;
    let token = issuer.token(&Issuer::claims());
    *issuer.published.keys.lock().await = vec![signing_key("k2").1];
    assert_eq!(issuer.list(&token).await, StatusCode::OK);

    advance(Duration::from_mins(61)).await;
    let withdrawn = async {
        while issuer.list(&token).await == StatusCode::OK {
            tokio::task::yield_now().await;
        }
    };
    timeout(PATIENCE, withdrawn).await.unwrap();
}

#[tokio::test]
async fn known_keys_outlast_an_issuer_outage_for_one_day() {
    let issuer = Issuer::start().await;
    issuer.published.keys.lock().await.clear();
    let token = issuer.token(&Issuer::claims());

    advance(Duration::from_hours(2)).await;
    assert_eq!(issuer.list(&token).await, StatusCode::OK);
    advance(Duration::from_hours(23)).await;
    assert_eq!(issuer.list(&token).await, StatusCode::UNAUTHORIZED);
    // A replica that can check no token must not receive traffic.
    assert_eq!(
        issuer.app.get("/readyz").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
}
