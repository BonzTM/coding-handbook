//! The built binary from startup to drained exit.
//!
//! These tests read the real log stream. In-process capture is
//! unreliable because `tracing` caches filter decisions for the whole process.

use std::{
    io::{BufRead, BufReader, Lines, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

use exampleservice::config::KeySource;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};

use crate::{
    contract::{fixture, shape},
    issuer::{Issuer, PATIENCE},
};

pub(crate) struct Service {
    child: Child,
    logs: Lines<BufReader<ChildStdout>>,
    pub(crate) url: String,
}

pub(crate) struct Exit {
    success: bool,
    pub(crate) logs: Vec<Value>,
}

impl Exit {
    pub(crate) fn with_message(&self, message: &str) -> Vec<&Value> {
        let logs = self.logs.iter();
        logs.filter(|record| record["message"] == message).collect()
    }
}

impl Service {
    pub(crate) fn start(extra: &[(&str, &str)]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_exampleservice"))
            .env_clear()
            .envs([
                ("APP_ENV", "test"),
                ("STORAGE", "memory"),
                ("AUTH_ENABLED", "false"),
            ])
            .envs([("HTTP_HOST", "127.0.0.1"), ("HTTP_PORT", "0")])
            .env("SHUTDOWN_DRAIN_DELAY", "50ms")
            .envs(extra.iter().copied())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut logs = BufReader::new(child.stdout.take().unwrap()).lines();
        let addr = logs
            .by_ref()
            .find_map(|line| {
                let record: Value = serde_json::from_str(&line.unwrap()).unwrap();
                record["addr"].as_str().map(str::to_owned)
            })
            .unwrap();
        Self {
            child,
            logs,
            url: format!("http://{addr}"),
        }
    }

    fn terminate(&self) {
        let pid = self.child.id().to_string();
        let sent = Command::new("kill").args(["-TERM", &pid]).status();
        assert!(sent.unwrap().success());
    }

    /// Sends SIGTERM and collects everything the process wrote after startup.
    pub(crate) fn stop(mut self) -> Exit {
        self.terminate();
        self.exit()
    }

    fn exit(&mut self) -> Exit {
        let lines = self.logs.by_ref().map(Result::unwrap);
        let logs = lines.map(|line| serde_json::from_str(&line).unwrap());
        Exit {
            logs: logs.collect(),
            success: self.child.wait().unwrap().success(),
        }
    }
}

// A failed assertion must not leave the process running.
impl Drop for Service {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

#[tokio::test]
async fn requests_are_logged_and_writes_are_audited_until_sigterm() {
    let service = Service::start(&[]);
    let client = Client::new();
    let created = client
        .post(format!("{}/widgets", service.url))
        .header("idempotency-key", "k1")
        .header("x-request-id", "req-1")
        .header("x-forwarded-for", "198.51.100.1")
        .json(&json!({ "name": "Private name" }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let location = created.headers()["location"].to_str().unwrap().to_owned();
    let missing = client.get(format!("{}/widgets/absent?secret=x", service.url));
    let missing = missing.send().await.unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    // An idle keep-alive connection must not hold up the drain.
    let exit = service.stop();
    assert!(exit.success);

    let access = exit.with_message("request completed");
    assert_eq!(access.len(), 2);
    let mut expected = fixture("log-record.json");
    // No collector is configured, so no trace is active.
    for name in ["trace_id", "span_id"] {
        expected.as_object_mut().unwrap().remove(name);
    }
    assert_eq!(shape(access[0]), shape(&expected));
    assert_eq!(access[0]["request_id"], "req-1");
    assert_eq!(access[1]["http_route"], "/widgets/{id}");
    assert_eq!(access[1]["http_status"], 404);

    let [record] = exit.with_message("audit event")[..] else {
        panic!("only the write is audited: {:?}", exit.logs);
    };
    assert_eq!(record["stream"], "audit");
    assert_eq!(record["source"], "127.0.0.1", "the peer is not trusted");
    assert_eq!(record["actor"], "local-dev");
    assert_eq!(record["action"], "POST /widgets");
    assert_eq!(record["resource"], location.as_str());
    assert_eq!(record["result"], "success");
    assert_eq!(record["request_id"], "req-1");
    let logs = json!(exit.logs).to_string();
    assert!(!logs.contains("Private name") && !logs.contains("secret"));
}

/// The role decides before the body does. The denial is one audit record.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reader_who_sends_an_invalid_body_is_denied_and_audited_once() {
    let issuer = Issuer::start().await;
    let config = &issuer.config;
    let KeySource::Discovery(discovery) = &config.keys else {
        panic!("the test issuer publishes a discovery document");
    };
    let service = Service::start(&[
        ("AUTH_ENABLED", "true"),
        ("AUTH_ISSUER", &config.issuer),
        ("AUTH_AUDIENCE", &config.audience),
        ("AUTH_JWKS_URL", discovery.join("keys").unwrap().as_str()),
    ]);
    let client = Client::new();
    let ready = format!("{}/readyz", service.url);
    let loaded = async {
        while client.get(&ready).send().await.unwrap().status() != StatusCode::OK {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(PATIENCE, loaded).await.unwrap();

    let write = client.post(format!("{}/widgets", service.url));
    let write = write.bearer_auth(issuer.token(&Issuer::claims()));
    let answer = write.body("not JSON").send().await.unwrap();
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);

    let exit = service.stop();
    let [record] = exit.with_message("audit event")[..] else {
        panic!("one denial is one record: {:?}", exit.logs);
    };
    assert_eq!(record["result"], "denied");
    assert_eq!(record["actor"], "user-1");
    assert_eq!(record["tenant"], "t1");
    assert_eq!(record["action"], "POST /widgets");
}

#[test]
fn a_write_that_is_cut_short_is_audited_as_unknown() {
    let service = Service::start(&[
        ("HTTP_REQUEST_TIMEOUT", "100ms"),
        ("HTTP_TRUSTED_PROXIES", "127.0.0.0/8"),
        // Audit records ignore the log level. Startup needs the address line.
        (
            "LOG_LEVEL",
            "error,exampleservice=info,exampleservice::http=off",
        ),
    ]);
    let mut stream = TcpStream::connect(service.url.trim_start_matches("http://")).unwrap();
    // The body never arrives, so the request timeout ends the request.
    let head = "POST /widgets HTTP/1.1\r\nhost: test\r\ncontent-type: application/json\r\n\
                idempotency-key: k1\r\nx-request-id: req-1\r\nx-forwarded-for: 198.51.100.1\r\n\
                content-length: 10\r\nconnection: close\r\n\r\n";
    stream.write_all(head.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 504"), "{response}");

    let exit = service.stop();
    assert_eq!(exit.with_message("request completed"), Vec::<&Value>::new());
    let [record] = exit.with_message("audit event")[..] else {
        panic!("the write must be audited: {:?}", exit.logs);
    };
    assert_eq!(record["result"], "unknown");
    assert_eq!(record["action"], "POST /widgets");
    assert_eq!(record["source"], "198.51.100.1");
    assert_eq!(record["request_id"], "req-1");
}

/// The dashboards find a failed refresh by these fields.
#[test]
fn an_issuer_that_does_not_answer_is_logged() {
    let service = Service::start(&[
        ("AUTH_ENABLED", "true"),
        ("AUTH_ISSUER", "http://127.0.0.1:1"),
        ("AUTH_AUDIENCE", "widgets"),
        // Long enough for the first refresh.
        ("SHUTDOWN_DRAIN_DELAY", "300ms"),
    ]);
    let exit = service.stop();
    let failures = exit.with_message("cannot refresh the signing keys");
    let failure = failures.first().unwrap();
    assert_eq!(failure["error_type"], "network");
    assert!(failure["error_message"].is_string());
    assert_eq!(failure.get("error"), None);
}

/// The container image has no shell, so the binary checks itself.
#[test]
fn the_health_check_reports_whether_the_service_is_alive() {
    let service = Service::start(&[]);
    let port = service.url.rsplit(':').next().unwrap().to_owned();
    let check = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_exampleservice"));
        let command = command.arg("healthcheck").env_clear();
        let output = command.env("HTTP_PORT", &port).output();
        output.unwrap().status.success()
    };
    assert!(check());
    assert!(service.stop().success);
    assert!(!check());
}

/// A load balancer sends requests until it notices that the process drains.
#[tokio::test]
async fn new_requests_are_served_during_the_drain_delay() {
    let mut service = Service::start(&[("SHUTDOWN_DRAIN_DELAY", "1s")]);
    service.terminate();
    // A new connection for each request.
    let status = async |path: &str| {
        let answer = Client::new().get(format!("{}{path}", service.url));
        answer.send().await.unwrap().status()
    };
    while status("/readyz").await == StatusCode::OK {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(status("/livez").await, StatusCode::OK);
    assert_eq!(status("/widgets").await, StatusCode::OK);
    assert!(service.exit().success);
}

/// A collector that does not answer must not hold up the process.
#[tokio::test]
async fn a_silent_collector_does_not_delay_the_exit() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", silent.local_addr().unwrap());
    let service = Service::start(&[("OTEL_EXPORTER_OTLP_ENDPOINT", &endpoint)]);
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let request = Client::new().get(format!("{}/widgets", service.url));
    let answer = request.header("traceparent", parent).send().await;
    assert_eq!(answer.unwrap().status(), StatusCode::OK);

    let started = Instant::now();
    let exit = service.stop();
    assert!(exit.success);
    assert!(started.elapsed() < Duration::from_secs(5));
    let access = exit.with_message("request completed");
    assert_eq!(shape(access[0]), shape(&fixture("log-record.json")));
    assert_eq!(access[0]["trace_id"], "4bf92f3577b34da6a3ce929d0e0e4736");
}
