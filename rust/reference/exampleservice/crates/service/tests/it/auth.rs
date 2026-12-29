//! Token verification against a local key set.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    http::{Request, StatusCode},
};
use exampleservice::{auth::Authenticator, config::AuthConfig, http::openapi};
use exampleservice_core::MemoryStore;
use http_body_util::{BodyExt, Full};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, get_current_timestamp};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::{
    contract::fixture,
    issuer::{Issuer, PATIENCE, refresh, sign, signing_key},
    support::{App, create_request},
};

/// An issuer and a service that trusts it.
struct Trust {
    issuer: Issuer,
    app: Arc<App>,
}

/// Moves the service's clock. Timers that are not due keep running normally.
async fn advance(by: Duration) {
    tokio::time::pause();
    tokio::time::advance(by).await;
    tokio::time::resume();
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

impl Trust {
    async fn start() -> Self {
        let issuer = Issuer::start().await;
        let auth = AuthConfig::Tokens(issuer.config.clone());
        let (verifier, refresher) = Authenticator::new(&auth).unwrap();
        let app = Arc::new(App::new(MemoryStore::default(), verifier));
        let status = app.get("/readyz").await.status;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        refresh(refresher);
        ready(&app).await;
        // Consume the signal of the first fetch.
        issuer.published.requested.notified().await;
        Self { issuer, app }
    }

    async fn list(&self, token: &str) -> StatusCode {
        self.app.send(list_request(token)).await.status
    }

    async fn list_with(&self, claims: &Value) -> StatusCode {
        self.list(&self.issuer.token(claims)).await
    }
}

fn list_request(token: &str) -> Request<Body> {
    Request::get("/widgets")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap()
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
    let trust = Trust::start().await;
    let token = trust.issuer.token(&Issuer::claims());
    assert_eq!(trust.list(&token).await, StatusCode::OK);

    let mut write = create_request("k1", r#"{"name":"One"}"#);
    // The scheme of RFC 9110 has no case.
    let bearer = format!("bearer {token}").parse().unwrap();
    write.headers_mut().insert("authorization", bearer);
    let reply = trust.app.send(write).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.json()["code"], "forbidden");
}

/// Such a caller must not learn whether its request is valid. The test takes the
/// routes from the published contract, so it covers a new route too.
#[tokio::test]
async fn a_caller_without_a_role_is_denied_before_its_request_is_read() {
    let trust = Trust::start().await;
    let token = trust.issuer.token(&with("roles", json!([])));
    let contract: Value = serde_json::from_str(&openapi().unwrap()).unwrap();
    let mut routes = 0;
    for (path, operations) in contract["paths"].as_object().unwrap() {
        for method in operations.as_object().unwrap().keys() {
            let read = Arc::new(AtomicBool::new(false));
            let seen = Arc::clone(&read);
            let body = Full::<Bytes>::from("not JSON").map_frame(move |frame| {
                seen.store(true, SeqCst);
                frame
            });
            // Every part is invalid: no key, no media type, a wrong query.
            let request = Request::builder()
                .method(method.to_uppercase().as_str())
                .uri(format!("{}?pageSize=x&cursor=x", path.replace("{id}", "x")))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::new(body))
                .unwrap();
            let reply = trust.app.send(request).await;
            assert_eq!(reply.status, StatusCode::FORBIDDEN, "{method} {path}");
            assert_eq!(reply.json()["code"], "forbidden");
            assert!(!read.load(SeqCst), "{method} {path} read the body");
            routes += 1;
        }
    }
    assert!(routes >= 3, "{contract}");
}

/// The token of the platform has more claims, and a list of audiences.
#[tokio::test]
async fn a_token_with_the_claims_of_the_platform_is_accepted() {
    let trust = Trust::start().await;
    let ours = Issuer::claims();
    let mut claims = fixture("access-token-claims.json");
    // Only the values that belong to one deployment change, and not their types.
    for name in ["iss", "exp", "iat"] {
        claims[name] = ours.get(name).unwrap_or(&json!(0)).clone();
    }
    claims["aud"][0] = ours["aud"].clone();
    claims["roles"][0] = ours["roles"][0].clone();
    assert_eq!(trust.list_with(&claims).await, StatusCode::OK);
}

#[tokio::test]
async fn tokens_that_fail_any_claim_check_are_rejected() {
    let trust = Trust::start().await;
    let now = get_current_timestamp();
    for (name, claims) in [
        ("wrong issuer", with("iss", json!("https://other.test"))),
        ("wrong audience", with("aud", json!("other"))),
        ("expired", with("exp", json!(now - 300))),
        ("not yet valid", with("nbf", json!(now + 300))),
        ("empty tenant", with("tenant_id", json!(""))),
        ("empty subject", with("sub", json!(""))),
        ("no expiry", without("exp")),
        ("no issuer", without("iss")),
        ("no audience", without("aud")),
        ("no subject", without("sub")),
        ("no tenant", without("tenant_id")),
    ] {
        let status = trust.list_with(&claims).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{name}");
    }
}

#[tokio::test]
async fn tokens_with_a_bad_signature_type_or_key_are_rejected() {
    let trust = Trust::start().await;
    let (key, claims) = (&trust.issuer.key, Issuer::claims());
    let header = |algorithm, typ: &str| {
        let mut header = Header::new(algorithm);
        header.typ = Some(typ.to_owned());
        header.kid = Some("k1".to_owned());
        header
    };
    let secret = EncodingKey::from_secret(b"guess").unwrap();
    for (name, token) in [
        ("forged", sign(&signing_key("k1").0, Some("k1"), &claims)),
        ("unknown key", sign(key, Some("k2"), &claims)),
        ("no key id", sign(key, None, &claims)),
        (
            "ID token",
            encode(&header(Algorithm::ES256, "JWT"), &claims, key).unwrap(),
        ),
        (
            "other algorithm",
            encode(&header(Algorithm::HS256, "at+jwt"), &claims, &secret).unwrap(),
        ),
        ("not a token", "x".to_owned()),
    ] {
        assert_eq!(trust.list(&token).await, StatusCode::UNAUTHORIZED, "{name}");
    }
}

#[tokio::test]
async fn rejection_body_does_not_name_the_failed_check() {
    let trust = Trust::start().await;
    let reply = trust.app.get("/widgets").await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.headers["www-authenticate"], "Bearer");
    assert_eq!(reply.json()["detail"], "a valid bearer token is required");
}

#[tokio::test]
async fn a_rotated_key_is_found_after_the_refresh_interval() {
    let trust = Trust::start().await;
    let (key, jwk) = signing_key("k2");
    trust.issuer.published.keys.lock().await.push(jwk);
    let token = sign(&key, Some("k2"), &Issuer::claims());

    assert_eq!(trust.list(&token).await, StatusCode::UNAUTHORIZED);
    advance(Duration::from_secs(61)).await;
    assert_eq!(trust.list(&token).await, StatusCode::OK);
}

#[tokio::test]
async fn a_client_that_disconnects_does_not_abort_a_key_refresh() {
    let trust = Trust::start().await;
    let (key, jwk) = signing_key("k2");
    advance(Duration::from_secs(61)).await;

    // The key set stalls while an unknown key id triggers a refresh.
    let published = Arc::clone(&trust.issuer.published);
    let mut keys = published.keys.lock().await;
    let unknown = sign(&trust.issuer.key, Some("unknown"), &Issuer::claims());
    let app = Arc::clone(&trust.app);
    let request = tokio::spawn(async move { app.send(list_request(&unknown)).await.status });
    let requested = published.requested.notified();
    timeout(PATIENCE, requested).await.unwrap();
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    keys.push(jwk);
    drop(keys);

    let token = sign(&key, Some("k2"), &Issuer::claims());
    assert_eq!(trust.list(&token).await, StatusCode::OK);
}

#[tokio::test]
async fn an_issuer_that_hangs_does_not_delay_known_keys() {
    let trust = Trust::start().await;
    let token = trust.issuer.token(&Issuer::claims());
    // The hourly refresh starts and never gets an answer.
    let stalled = trust.issuer.published.keys.lock().await;
    advance(Duration::from_mins(61)).await;
    let requested = trust.issuer.published.requested.notified();
    timeout(PATIENCE, requested).await.unwrap();

    let answer = timeout(Duration::from_secs(1), trust.list(&token)).await;
    assert_eq!(answer.unwrap(), StatusCode::OK);
    drop(stalled);
}

#[tokio::test]
async fn a_withdrawn_key_stops_working_after_the_hourly_refresh() {
    let trust = Trust::start().await;
    let token = trust.issuer.token(&Issuer::claims());
    *trust.issuer.published.keys.lock().await = vec![signing_key("k2").1];
    assert_eq!(trust.list(&token).await, StatusCode::OK);

    advance(Duration::from_mins(61)).await;
    let withdrawn = async {
        while trust.list(&token).await == StatusCode::OK {
            tokio::task::yield_now().await;
        }
    };
    timeout(PATIENCE, withdrawn).await.unwrap();
}

#[tokio::test]
async fn known_keys_outlast_an_issuer_outage_for_one_day() {
    let trust = Trust::start().await;
    trust.issuer.published.keys.lock().await.clear();
    let token = trust.issuer.token(&Issuer::claims());

    advance(Duration::from_hours(2)).await;
    assert_eq!(trust.list(&token).await, StatusCode::OK);
    advance(Duration::from_hours(23)).await;
    assert_eq!(trust.list(&token).await, StatusCode::UNAUTHORIZED);
    // A replica that can check no token must not receive traffic.
    let status = trust.app.get("/readyz").await.status;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

/// The key set of one issuer must not sign tokens of another.
#[tokio::test]
async fn keys_of_another_issuer_are_not_loaded() {
    let mut issuer = Issuer::start().await;
    issuer.config.issuer = "https://other.test".to_owned();
    let auth = AuthConfig::Tokens(issuer.config);
    refresh(Authenticator::new(&auth).unwrap().1);
    let requested = issuer.published.requested.notified();
    let loaded = timeout(Duration::from_millis(200), requested).await;
    assert!(loaded.is_err());
}
