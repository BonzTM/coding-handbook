//! Widget routes, problem documents, limits, and probes.

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{
        Request, StatusCode,
        header::{ALLOW, CONTENT_TYPE, LOCATION, RETRY_AFTER},
    },
};
use exampleservice::{auth::Authenticator, config::AuthConfig};
use serde_json::json;
use tokio::time::{advance, timeout};
use tower::ServiceExt;

use crate::support::{App, FaultyStore, create_request};

const ONE: &str = r#"{"name":"One"}"#;
const FIRST: &str = "/widgets/00000000-0000-0000-0000-000000000000";

#[tokio::test]
async fn create_then_get_returns_the_documented_shape() {
    let app = App::in_memory();

    let created = app.create("k1", ONE).await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(created.headers[LOCATION], FIRST);
    assert_eq!(
        created.body,
        r#"{"id":"00000000-0000-0000-0000-000000000000","name":"One","createdAt":"2026-01-02T03:04:05Z"}"#
    );

    let fetched = app.get(FIRST).await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.body, created.body);
}

#[tokio::test]
async fn retry_replays_the_same_bytes() {
    let app = App::in_memory();
    let first = app.create("k1", ONE).await;
    // Same command with different formatting.
    let retry = app.create("k1", r#"{ "name": "One" }"#).await;

    assert_eq!(retry.status, StatusCode::CREATED);
    assert_eq!(retry.body, first.body);
    assert_eq!(retry.headers[LOCATION], first.headers[LOCATION]);
    assert_eq!(retry.headers[CONTENT_TYPE], "application/json");
    assert!(!first.headers.contains_key("idempotency-replayed"));
    assert_eq!(retry.headers["idempotency-replayed"], "true");
}

#[tokio::test]
async fn failures_map_to_their_status_and_code() {
    let app = App::in_memory();
    app.create("k1", ONE).await;
    let too_large = format!(r#"{{"name":"{}"}}"#, "n".repeat(1 << 20));
    let mut text = create_request("k5", ONE);
    text.headers_mut()
        .insert(CONTENT_TYPE, "text/plain".parse().unwrap());
    let delete = Request::delete("/widgets").body(Body::empty()).unwrap();
    let probe = Request::post("/livez").body(Body::empty()).unwrap();

    let cases = [
        (app.get("/widgets/absent").await, 404, "not_found"),
        (app.create("k2", ONE).await, 409, "widget_name_taken"),
        (
            app.create("k1", r#"{"name":"Two"}"#).await,
            422,
            "idempotency_key_reused",
        ),
        (app.create("a b", ONE).await, 400, "idempotency_key_invalid"),
        (
            app.create("k3", "{not json").await,
            400,
            "malformed_request",
        ),
        (app.create("k4", &too_large).await, 413, "payload_too_large"),
        (app.send(text).await, 415, "unsupported_media_type"),
        (app.get("/nowhere").await, 404, "not_found"),
        (app.send(delete).await, 405, "method_not_allowed"),
        (app.send(probe).await, 405, "method_not_allowed"),
    ];
    for (reply, status, code) in cases {
        let problem = reply.json();
        assert_eq!(reply.status, status, "{}", reply.body);
        assert_eq!(reply.headers[CONTENT_TYPE], "application/problem+json");
        assert_eq!(problem["code"], code);
        assert_eq!(problem["status"], status);
        let id = reply.headers["x-request-id"].to_str().unwrap();
        assert_eq!(problem["requestId"], id);
        assert_eq!(reply.headers["x-content-type-options"], "nosniff");
        assert_eq!(reply.headers["referrer-policy"], "no-referrer");
        assert_eq!(reply.headers["cache-control"], "no-store");
    }
}

#[tokio::test]
async fn a_wrong_method_names_the_right_ones() {
    let app = App::in_memory();
    let request = Request::delete("/widgets").body(Body::empty()).unwrap();
    let reply = app.send(request).await;
    assert_eq!(reply.headers[ALLOW], "GET,HEAD,POST");
}

#[tokio::test]
async fn every_invalid_field_is_reported_without_its_value() {
    let app = App::in_memory();
    for (body, expected) in [
        (r"{}", json!([["name", "required"]])),
        (r#"{"name":null}"#, json!([["name", "required"]])),
        (r#"{"name":987654321}"#, json!([["name", "invalid_type"]])),
        (r#"["marked"]"#, json!([["", "invalid_type"]])),
        (
            r#"{"name":"","colour":"marked"}"#,
            json!([["name", "required"], ["colour", "unknown_field"]]),
        ),
        (
            r#"{"name":"One","id":"marked"}"#,
            json!([["id", "unknown_field"]]),
        ),
    ] {
        let reply = app.create("k1", body).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{body}");
        let problem = reply.json();
        assert_eq!(problem["code"], "validation_failed");
        let errors = problem["errors"].as_array().unwrap().iter();
        let found: Vec<_> = errors
            .map(|error| [&error["field"], &error["code"]])
            .collect();
        assert_eq!(json!(found), expected, "{body}");
        assert!(!reply.body.contains("marked") && !reply.body.contains("987654321"));
    }
}

#[tokio::test]
async fn query_values_are_checked_together() {
    let app = App::in_memory();
    let reply = app.get("/widgets?pageSize=0&cursor=%21").await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    let problem = reply.json();
    assert_eq!(problem["errors"][0]["field"], "pageSize");
    assert_eq!(problem["errors"][0]["code"], "out_of_range");
    assert_eq!(problem["errors"][1]["field"], "cursor");
    let clamped = app.get("/widgets?pageSize=5000").await;
    assert_eq!(clamped.status, StatusCode::OK);
}

#[tokio::test]
async fn only_well_formed_request_ids_are_kept() {
    let app = App::in_memory();
    for (sent, kept) in [
        ("req-1_a.B", true),
        (&*"x".repeat(65), false),
        ("a b", false),
        ("a\"b", false),
    ] {
        let mut request = create_request("k1", ONE);
        let id = sent.parse().unwrap();
        request.headers_mut().insert("x-request-id", id);
        let reply = app.send(request).await;
        let returned = reply.headers["x-request-id"].to_str().unwrap();
        assert_eq!(returned == sent, kept, "{sent}");
        assert!(kept || returned.len() == 36);
    }
}

#[tokio::test]
async fn list_pages_until_the_cursor_is_null() {
    let app = App::in_memory();
    for name in ["a", "b", "c"] {
        app.create(name, &json!({ "name": name }).to_string()).await;
    }
    let first = app.get("/widgets?pageSize=2").await.json();
    assert_eq!(first["items"].as_array().unwrap().len(), 2);

    let cursor = first["nextCursor"].as_str().unwrap();
    let last = app
        .get(&format!("/widgets?pageSize=2&cursor={cursor}"))
        .await;
    assert_eq!(last.json()["items"][0]["name"], "c");
    assert_eq!(last.json()["nextCursor"], json!(null));
}

#[tokio::test(start_paused = true)]
async fn server_faults_stay_opaque() {
    for (store, status, code) in [
        (FaultyStore::Unavailable, 503, "dependency_unavailable"),
        (FaultyStore::Faulty, 500, "internal_error"),
        (FaultyStore::Hangs, 504, "deadline_exceeded"),
        (FaultyStore::Panics, 500, "internal_error"),
    ] {
        let reply = App::local(store).get(FIRST).await;
        assert_eq!(reply.status, status, "{store:?}");
        assert_eq!(reply.json()["code"], code);
        assert!(!reply.body.contains("hunter2"));
        assert_ne!(reply.json()["requestId"], "");
    }
}

#[tokio::test(start_paused = true)]
async fn a_request_over_the_limit_is_rejected_at_once() {
    let authenticator = Authenticator::new(&AuthConfig::Disabled).unwrap().0;
    let flags = ["--http-max-concurrent-requests=1"];
    let app = Arc::new(App::with_flags(FaultyStore::Hangs, authenticator, &flags));
    let request = Request::get(FIRST).body(Body::empty()).unwrap();
    let running = tokio::spawn(app.router().oneshot(request));
    tokio::task::yield_now().await;

    let rejected = app.get(FIRST).await;
    assert_eq!(rejected.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(rejected.json()["code"], "overloaded");
    assert_eq!(rejected.headers[RETRY_AFTER], "1");
    // Probes do not count.
    assert_eq!(app.get("/livez").await.status, StatusCode::OK);
    running.abort();
}

#[tokio::test(start_paused = true)]
async fn readiness_follows_storage_and_shutdown() {
    let app = App::in_memory();
    assert_eq!(app.get("/readyz").await.status, StatusCode::OK);
    app.draining.cancel();
    let draining = app.get("/readyz").await.status;
    assert_eq!(draining, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(app.get("/livez").await.status, StatusCode::OK);

    // The check of a hanging store ends after one second.
    for store in [FaultyStore::Unavailable, FaultyStore::Hangs] {
        let broken = App::local(store);
        let answer = timeout(Duration::from_millis(1100), broken.get("/readyz")).await;
        assert_eq!(answer.unwrap().status, StatusCode::SERVICE_UNAVAILABLE);
        // The next probe gets the same answer without a check.
        let cached = timeout(Duration::from_millis(1), broken.get("/readyz")).await;
        assert_eq!(cached.unwrap().status, StatusCode::SERVICE_UNAVAILABLE);
        advance(Duration::from_secs(1)).await;
        assert_eq!(broken.get("/livez").await.status, StatusCode::OK);
    }
}

#[tokio::test(start_paused = true)]
async fn abandoned_requests_are_still_counted() {
    let app = App::local(FaultyStore::Hangs);
    let abandoned = timeout(Duration::from_secs(1), app.get(FIRST)).await;
    assert!(abandoned.is_err());
    assert_eq!(app.request_counts(), ["GET /widgets/{id} 499: 1"]);
}

#[tokio::test]
async fn metrics_name_routes_and_never_paths_or_probes() {
    let app = App::in_memory();
    app.get("/widgets/secret-id").await;
    app.get("/unknown/path").await;
    app.get("/livez").await;
    let odd = Request::builder().method("BREW").uri("/widgets");
    app.send(odd.body(Body::empty()).unwrap()).await;
    assert_eq!(
        app.request_counts(),
        [
            "GET - 404: 1",
            "GET /widgets/{id} 404: 1",
            "_OTHER /widgets 405: 1",
        ]
    );
}
