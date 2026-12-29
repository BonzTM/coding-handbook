//! Widget routes, the error envelope, and probes.

use std::time::Duration;

use axum::{
    body::Body,
    http::{
        Request, StatusCode,
        header::{ALLOW, CONTENT_TYPE, LOCATION},
    },
};
use serde_json::json;
use tokio::time::timeout;

use crate::support::{App, FaultyStore, create_request};

const ONE: &str = r#"{"id":"w1","name":"One"}"#;

#[tokio::test]
async fn create_then_get_returns_the_documented_shape() {
    let app = App::in_memory().await;

    let created = app.create("k1", ONE).await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(created.headers[LOCATION], "/widgets/w1");
    assert_eq!(
        created.body,
        r#"{"id":"w1","name":"One","created_at":"2026-01-02T03:04:05Z"}"#
    );

    let fetched = app.get("/widgets/w1").await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.body, created.body);
}

#[tokio::test]
async fn retry_replays_the_same_bytes() {
    let app = App::in_memory().await;
    let first = app.create("k1", ONE).await;
    // Same command with different formatting and an unknown field.
    let retry = app
        .create("k1", r#"{ "name": "One", "id": "w1", "colour": "red" }"#)
        .await;

    assert_eq!(retry.status, StatusCode::CREATED);
    assert_eq!(retry.body, first.body);
    assert!(!first.headers.contains_key("idempotency-replayed"));
    assert_eq!(retry.headers["idempotency-replayed"], "true");
}

#[tokio::test]
async fn domain_failures_map_to_their_status_and_code() {
    let app = App::in_memory().await;
    app.create("k1", ONE).await;
    let too_large = format!(r#"{{"id":"w1","name":"{}"}}"#, "n".repeat(70_000));

    let cases = [
        (app.get("/widgets/absent").await, 404, "widget_not_found"),
        (app.create("k2", ONE).await, 409, "widget_already_exists"),
        (
            app.create("k1", r#"{"id":"w2","name":"Two"}"#).await,
            422,
            "idempotency_key_reused",
        ),
        (app.create("k3", "{not json").await, 400, "invalid_argument"),
        (app.create("k4", &too_large).await, 413, "body_too_large"),
        (
            app.get("/widgets?cursor=%21").await,
            400,
            "invalid_argument",
        ),
        (
            app.get("/widgets?page_size=x").await,
            400,
            "invalid_argument",
        ),
        (app.get("/nowhere").await, 404, "route_not_found"),
        (
            app.send(Request::delete("/widgets").body(Body::empty()).unwrap())
                .await,
            405,
            "method_not_allowed",
        ),
    ];
    for (reply, status, code) in cases {
        assert_eq!(reply.status, status, "{}", reply.body);
        assert_eq!(reply.json()["code"], code);
        assert_eq!(
            reply.json()["request_id"],
            reply.headers["x-request-id"].to_str().unwrap()
        );
    }
}

#[tokio::test]
async fn failures_keep_the_headers_that_explain_them() {
    let app = App::in_memory().await;
    let request = Request::delete("/widgets").body(Body::empty()).unwrap();
    let reply = app.send(request).await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(reply.headers[ALLOW], "GET,HEAD,POST");
    assert_eq!(reply.headers[CONTENT_TYPE], "application/json");
}

#[tokio::test]
async fn validation_reports_every_field() {
    let app = App::in_memory().await;
    let mut request = create_request("k1", r#"{"id":"bad id"}"#);
    request
        .headers_mut()
        .insert("x-request-id", "req-1".parse().unwrap());

    let reply = app.send(request).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.json(),
        json!({
            "code": "validation_failed",
            "message": "the request has invalid fields",
            "fields": [
                {
                    "field": "id",
                    "code": "invalid_format",
                    "message": "must contain only letters, digits, hyphens, and underscores"
                },
                { "field": "name", "code": "required", "message": "must not be empty" }
            ],
            "request_id": "req-1"
        })
    );
}

#[tokio::test]
async fn create_requires_an_idempotency_key() {
    let app = App::in_memory().await;
    let mut request = create_request("unused", ONE);
    request.headers_mut().remove("idempotency-key");

    let reply = app.send(request).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.json()["fields"][0]["field"], "Idempotency-Key");
}

#[tokio::test]
async fn malformed_request_ids_are_replaced() {
    let app = App::in_memory().await;
    let mut request = create_request("k1", ONE);
    let long = "x".repeat(65);
    request
        .headers_mut()
        .insert("x-request-id", long.parse().unwrap());

    let reply = app.send(request).await;
    assert_eq!(reply.headers["x-request-id"].len(), 36);
}

#[tokio::test]
async fn list_pages_until_the_cursor_is_absent() {
    let app = App::in_memory().await;
    for id in ["a", "b", "c"] {
        app.create(id, &format!(r#"{{"id":"{id}","name":"n"}}"#))
            .await;
    }
    let first = app.get("/widgets?page_size=2").await.json();
    assert_eq!(first["items"].as_array().unwrap().len(), 2);

    let cursor = first["next_cursor"].as_str().unwrap();
    let last = app
        .get(&format!("/widgets?page_size=2&cursor={cursor}"))
        .await
        .json();
    assert_eq!(last["items"][0]["id"], "c");
    assert!(last.get("next_cursor").is_none());
}

#[tokio::test(start_paused = true)]
async fn server_faults_stay_opaque() {
    for (store, status, code) in [
        (FaultyStore::Unavailable, 503, "unavailable"),
        (FaultyStore::Hangs, 503, "unavailable"),
        (FaultyStore::Panics, 500, "internal"),
    ] {
        let reply = App::local(store).await.get("/widgets/w1").await;
        assert_eq!(reply.status, status, "{store:?}");
        assert_eq!(reply.json()["code"], code);
        assert!(!reply.body.contains("hunter2"));
        assert_ne!(reply.json()["request_id"], "");
    }
}

#[tokio::test]
async fn readiness_follows_storage_and_shutdown() {
    let app = App::in_memory().await;
    assert_eq!(app.get("/readyz").await.status, StatusCode::OK);
    app.stopping.cancel();
    assert_eq!(
        app.get("/readyz").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(app.get("/livez").await.status, StatusCode::OK);

    let broken = App::local(FaultyStore::Unavailable).await;
    assert_eq!(
        broken.get("/readyz").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(broken.get("/livez").await.status, StatusCode::OK);
}

#[tokio::test(start_paused = true)]
async fn abandoned_requests_are_still_counted() {
    let app = App::local(FaultyStore::Hangs).await;
    let abandoned = timeout(Duration::from_secs(1), app.get("/widgets/w1")).await;
    assert!(abandoned.is_err());
    let labels = r#"{method="GET",route="/widgets/{id}",status="499"}"#;
    assert!(app.get("/metrics").await.body.contains(labels));
}

#[tokio::test]
async fn metrics_label_routes_not_paths() {
    let app = App::in_memory().await;
    app.get("/widgets/secret-id").await;
    app.get("/unknown/path").await;
    let odd = Request::builder()
        .method("BREW")
        .uri("/widgets")
        .body(Body::empty());
    app.send(odd.unwrap()).await;

    let text = app.get("/metrics").await.body;
    let series = "http_server_request_duration_seconds_count";
    for labels in [
        r#"{method="GET",route="/widgets/{id}",status="404"}"#,
        r#"{method="GET",route="unmatched",status="404"}"#,
        r#"{method="OTHER",route="/widgets",status="405"}"#,
    ] {
        assert!(
            text.contains(&format!("{series}{labels} 1")),
            "{labels}\n{text}"
        );
    }
    assert!(!text.contains("secret-id"));
}
