//! Widget methods, status mapping, deadlines, and draining.

use std::{sync::Arc, time::Duration};

use examplegrpc_api::widget_v1::{GetWidgetRequest, ListWidgetsRequest};
use examplegrpc_core::MemoryStore;
use tokio::{
    sync::Notify,
    time::{sleep, timeout},
};
use tonic::{Code, Request, transport::Endpoint};
use tonic_health::pb::{HealthCheckRequest, health_client::HealthClient};
use tonic_types::StatusExt;

use crate::{
    issuer::{Issuer, PATIENCE, sign, signing_key},
    support::{FaultyStore, create, start_local, start_with},
};

fn get(id: &str) -> GetWidgetRequest {
    GetWidgetRequest { id: id.to_owned() }
}

#[tokio::test]
async fn created_widget_can_be_read_back() {
    let mut client = start_local(MemoryStore::default(), &[])
        .await
        .client()
        .await;
    let created = client.create_widget(create("w1", "One")).await.unwrap();
    assert!(created.metadata().contains_key("x-request-id"));

    let widget = created.into_inner().widget.unwrap();
    assert_eq!(widget.created_at.unwrap().seconds, 1_767_323_045);
    let fetched = client.get_widget(get("w1")).await.unwrap().into_inner();
    assert_eq!(fetched.widget.unwrap(), widget);
}

#[tokio::test]
async fn domain_failures_map_to_status_codes() {
    let mut client = start_local(MemoryStore::default(), &[])
        .await
        .client()
        .await;
    client.create_widget(create("w1", "One")).await.unwrap();

    let duplicate = client.create_widget(create("w1", "One")).await.unwrap_err();
    assert_eq!(duplicate.code(), Code::AlreadyExists);
    let missing = client.get_widget(get("w2")).await.unwrap_err();
    assert_eq!(missing.code(), Code::NotFound);
}

#[tokio::test]
async fn validation_failures_carry_one_violation_per_field() {
    let mut client = start_local(MemoryStore::default(), &[])
        .await
        .client()
        .await;
    let status = client
        .create_widget(create("bad id", ""))
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument);

    let details = status.get_error_details();
    let violations = &details.bad_request().unwrap().field_violations;
    let fields: Vec<_> = violations
        .iter()
        .map(|violation| violation.field.as_str())
        .collect();
    assert_eq!(fields, ["id", "name"]);

    let bad_token = ListWidgetsRequest {
        page_size: 1,
        page_token: "!".to_owned(),
    };
    let status = client.list_widgets(bad_token).await.unwrap_err();
    let details = status.get_error_details();
    let violations = &details.bad_request().unwrap().field_violations;
    assert_eq!(violations.first().unwrap().field, "page_token");
}

#[tokio::test]
async fn a_negative_page_size_is_rejected() {
    let server = start_local(MemoryStore::default(), &[]).await;
    let request = ListWidgetsRequest {
        page_size: -1,
        page_token: String::new(),
    };
    let status = server.client().await.list_widgets(request).await;
    let status = status.unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument);
    let details = status.get_details_bad_request().unwrap();
    assert_eq!(details.field_violations[0].field, "page_size");
}

#[tokio::test]
async fn pages_continue_from_the_token() {
    let mut client = start_local(MemoryStore::default(), &[])
        .await
        .client()
        .await;
    for id in ["a", "b", "c"] {
        client.create_widget(create(id, "n")).await.unwrap();
    }
    let mut seen = Vec::new();
    let mut page_token = String::new();
    loop {
        let request = ListWidgetsRequest {
            page_size: 2,
            page_token,
        };
        let page = client.list_widgets(request).await.unwrap().into_inner();
        seen.extend(page.widgets.into_iter().map(|widget| widget.id));
        page_token = page.next_page_token;
        if page_token.is_empty() {
            break;
        }
    }
    assert_eq!(seen, ["a", "b", "c"]);
}

#[tokio::test]
async fn calls_need_an_access_token_with_the_right_role() {
    let issuer = Issuer::start().await;
    // During a rotation, the issuer publishes both keys.
    let (next_key, published) = signing_key("k2");
    issuer.published.keys.lock().await.push(published);
    let server = start_with(
        MemoryStore::default(),
        &["--tls-mode=plaintext"],
        Some(&issuer),
    );
    let server = server.await.unwrap();
    let mut client = server.client().await;
    let with_token = |id: &str, token: Option<String>| {
        let mut request = Request::new(get(id));
        if let Some(token) = token {
            let value = format!("Bearer {token}").parse().unwrap();
            request.metadata_mut().insert("authorization", value);
        }
        request
    };
    let reader = issuer.token(&Issuer::claims());
    for (token, expected) in [
        (None, Code::Unauthenticated),
        (Some(String::new()), Code::Unauthenticated),
        (Some("wrong".to_owned()), Code::Unauthenticated),
        (Some(reader.clone()), Code::NotFound),
        (
            Some(sign(&next_key, Some("k2"), &Issuer::claims())),
            Code::NotFound,
        ),
    ] {
        let status = client.get_widget(with_token("w1", token)).await;
        assert_eq!(status.unwrap_err().code(), expected);
    }

    let mut write = Request::new(create("w1", "One"));
    let value = format!("Bearer {reader}").parse().unwrap();
    write.metadata_mut().insert("authorization", value);
    let denied = client.create_widget(write).await.unwrap_err();
    assert_eq!(denied.code(), Code::PermissionDenied);

    // A load balancer has no token.
    let endpoint = Endpoint::from_shared(format!("http://{}", server.addr)).unwrap();
    let mut health = HealthClient::new(endpoint.connect().await.unwrap());
    let service = "widget.v1.WidgetService".to_owned();
    health.check(HealthCheckRequest { service }).await.unwrap();
}

#[tokio::test]
async fn server_faults_stay_opaque() {
    for (store, code) in [
        (FaultyStore::Unavailable, Code::Unavailable),
        (FaultyStore::Faulty, Code::Internal),
        (FaultyStore::Panics, Code::Internal),
    ] {
        let mut client = start_local(store.clone(), &[]).await.client().await;
        let status = client.get_widget(get("w1")).await.unwrap_err();
        assert_eq!(status.code(), code, "{store:?}");
        assert!(!status.message().contains("hunter2"));
    }
}

#[tokio::test]
async fn calls_that_time_out_are_still_counted() {
    let server = start_local(FaultyStore::Hangs, &["--grpc-call-timeout=50ms"]).await;
    let status = server
        .client()
        .await
        .get_widget(get("w1"))
        .await
        .unwrap_err();
    // An alert must be able to tell this from a client that went away.
    assert_eq!(status.code(), Code::DeadlineExceeded);
    let expected = "widget.v1.WidgetService/GetWidget DEADLINE_EXCEEDED: 1";
    assert_eq!(server.call_counts(), [expected]);
}

#[tokio::test]
async fn the_deadline_of_the_client_ends_the_work() {
    let server = start_local(FaultyStore::Hangs, &[]).await;
    let mut request = Request::new(get("w1"));
    request.set_timeout(Duration::from_millis(300));
    server.client().await.get_widget(request).await.unwrap_err();
    // The server stops long before its own limit of 10 s. A unit test proves
    // the status, because the timer of `tonic` can win on a busy machine.
    let counted = async {
        while server.call_counts().is_empty() {
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(5), counted).await.unwrap();
}

#[tokio::test]
async fn calls_over_the_limit_are_refused_at_once() {
    let (started, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let store = FaultyStore::Held(Arc::clone(&started), Arc::clone(&release));
    let server = start_local(store, &["--grpc-max-concurrent-calls=1"]).await;
    let mut client = server.client().await;
    let mut other = client.clone();
    let running = tokio::spawn(async move { client.get_widget(get("w1")).await });
    timeout(PATIENCE, started.notified()).await.unwrap();

    let refused = other.get_widget(get("w2")).await.unwrap_err();
    assert_eq!(refused.code(), Code::ResourceExhausted);
    assert!(refused.get_details_retry_info().is_some());
    // A load balancer must still see that this replica works.
    let endpoint = Endpoint::from_shared(format!("http://{}", server.addr)).unwrap();
    let mut health = HealthClient::new(endpoint.connect().await.unwrap());
    let service = String::new();
    health.check(HealthCheckRequest { service }).await.unwrap();
    release.notify_one();
    running.await.unwrap().unwrap_err();
}

/// Such a caller must not learn whether its request is valid.
#[tokio::test]
async fn a_missing_role_is_reported_before_an_invalid_request() {
    let issuer = Issuer::start().await;
    let flags = ["--app-env=test", "--tls-mode=plaintext"];
    let server = start_with(MemoryStore::default(), &flags, Some(&issuer));
    let mut client = server.await.unwrap().client().await;
    let mut claims = Issuer::claims();
    claims["roles"] = serde_json::json!([]);
    let token = format!("Bearer {}", issuer.token(&claims));

    let write = authorized(create("", ""), &token);
    let write = client.create_widget(write).await.unwrap_err();
    assert_eq!(write.code(), Code::PermissionDenied);
    let read = client.get_widget(authorized(get(""), &token)).await;
    assert_eq!(read.unwrap_err().code(), Code::PermissionDenied);
    let list = ListWidgetsRequest {
        page_size: -1,
        page_token: "x".to_owned(),
    };
    let list = client.list_widgets(authorized(list, &token)).await;
    assert_eq!(list.unwrap_err().code(), Code::PermissionDenied);
}

fn authorized<T>(message: T, token: &str) -> Request<T> {
    let mut request = Request::new(message);
    let token = token.parse().unwrap();
    request.metadata_mut().insert("authorization", token);
    request
}

/// Clients that balance the load ask only the health service.
#[tokio::test]
async fn health_answers_like_the_readiness_probe() {
    let issuer = Issuer::start().await;
    let held = issuer.published.keys.lock().await;
    let flags = ["--app-env=test", "--tls-mode=plaintext"];
    let server = start_with(MemoryStore::default(), &flags, Some(&issuer));
    let server = server.await.unwrap();
    let endpoint = Endpoint::from_shared(format!("http://{}", server.addr)).unwrap();
    let mut health = HealthClient::new(endpoint.connect().await.unwrap());
    let mut status = async |service: &str| {
        let service = service.to_owned();
        let answer = health.check(HealthCheckRequest { service }).await;
        answer.unwrap().into_inner().status
    };
    // No token can be checked yet.
    for service in ["", "widget.v1.WidgetService"] {
        assert_eq!(status(service).await, 2, "{service:?}");
    }
    drop(held);
    let serving = async {
        while status("widget.v1.WidgetService").await != 1 {
            sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(PATIENCE, serving).await.unwrap();
}

#[tokio::test]
async fn stopping_waits_for_running_calls() {
    let (started, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let store = FaultyStore::Held(Arc::clone(&started), Arc::clone(&release));
    let server = start_local(store, &[]).await;
    let mut client = server.client().await;
    let call = tokio::spawn(async move { client.get_widget(get("w1")).await });
    timeout(PATIENCE, started.notified()).await.unwrap();

    server.stop();
    tokio::task::yield_now().await;
    assert!(!server.serving.is_finished());
    release.notify_one();
    // The call got its answer instead of losing its connection.
    let status = call.await.unwrap().unwrap_err();
    assert_eq!(status.code(), Code::Unavailable);
    assert_eq!(status.message(), "try again later");
    timeout(PATIENCE, server.serving)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn stopping_ends_open_health_watches() {
    let server = start_local(MemoryStore::default(), &[]).await;
    let endpoint = Endpoint::from_shared(format!("http://{}", server.addr)).unwrap();
    let mut health = HealthClient::new(endpoint.connect().await.unwrap());
    let request = HealthCheckRequest {
        service: "widget.v1.WidgetService".to_owned(),
    };
    let mut updates = health.watch(request).await.unwrap().into_inner();
    while updates.message().await.unwrap().unwrap().status != 1 {}

    // During the drain delay, the server still answers calls.
    server.draining.cancel();
    let draining = updates.message().await.unwrap().unwrap();
    assert_eq!(draining.status, 2);
    let answer = server.client().await.get_widget(get("w1")).await;
    assert_eq!(answer.unwrap_err().code(), Code::NotFound);
    server.stop();
    timeout(PATIENCE, server.serving)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn undeclared_methods_share_one_label() {
    let issuer = Issuer::start().await;
    let server = start_with(
        MemoryStore::default(),
        &["--tls-mode=plaintext"],
        Some(&issuer),
    );
    let server = server.await.unwrap();
    let endpoint = Endpoint::from_shared(format!("http://{}", server.addr)).unwrap();
    let mut client = tonic::client::Grpc::new(endpoint.connect().await.unwrap());
    // The authentication layer answers these before routing fails.
    for path in [
        "/widget.v1.WidgetService/Junk1",
        "/widget.v1.WidgetService/Junk2",
    ] {
        client.ready().await.unwrap();
        let codec = tonic_prost::ProstCodec::<GetWidgetRequest, GetWidgetRequest>::default();
        let call = client.unary(Request::new(get("w1")), path.parse().unwrap(), codec);
        assert_eq!(call.await.unwrap_err().code(), Code::Unauthenticated);
    }
    assert_eq!(server.call_counts(), ["unknown UNAUTHENTICATED: 2"]);
}

#[tokio::test]
async fn connections_over_the_limit_wait_for_a_slot() {
    let server = start_local(MemoryStore::default(), &["--grpc-max-connections=1"]).await;
    let mut first = server.client().await;
    first.get_widget(get("w1")).await.unwrap_err();

    // The connection is accepted, but the server does not serve it yet.
    let mut second = server.client().await;
    let waiting = timeout(Duration::from_millis(200), second.get_widget(get("w1")));
    assert!(waiting.await.is_err(), "the second client must wait");

    drop(first);
    let reply = timeout(PATIENCE, second.get_widget(get("w1"))).await;
    assert_eq!(reply.unwrap().unwrap_err().code(), Code::NotFound);
}
