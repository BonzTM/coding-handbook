//! The built binary from startup to drained exit, with its real log.

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

use examplegrpc_api::widget_v1::{GetWidgetRequest, widget_service_client::WidgetServiceClient};
use serde_json::Value;
use tonic::Request;

use crate::support::create;

/// Ends the process when an assertion fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

// Reading the log blocks one thread. The client needs another one to close its
// connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn calls_are_logged_and_writes_are_audited_until_sigterm() {
    let child = Command::new(env!("CARGO_BIN_EXE_examplegrpc"))
        .env_clear()
        .envs([("APP_ENV", "test"), ("TLS_MODE", "plaintext")])
        .envs([("AUTH_ENABLED", "false"), ("HTTP_HOST", "127.0.0.1")])
        .envs([("HTTP_PORT", "0"), ("GRPC_PORT", "0")])
        .envs([("SHUTDOWN_DRAIN_DELAY", "50ms")])
        .stdout(Stdio::piped())
        .spawn();
    let mut server = Running(child.unwrap());
    let lines = BufReader::new(server.0.stdout.take().unwrap()).lines();
    let mut logs = lines.map(|line| -> Value { serde_json::from_str(&line.unwrap()).unwrap() });
    let listening = logs
        .find(|record| record["message"] == "listening")
        .unwrap();

    let url = format!("http://{}", listening["grpc"].as_str().unwrap());
    let mut client = WidgetServiceClient::connect(url).await.unwrap();
    let mut write = Request::new(create("w1", "Private name"));
    let id = "req-1".parse().unwrap();
    write.metadata_mut().insert("x-request-id", id);
    client.create_widget(write).await.unwrap();
    let read = GetWidgetRequest {
        id: "w1".to_owned(),
    };
    client.get_widget(read).await.unwrap();
    drop(client);

    let pid = server.0.id().to_string();
    let sent = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(sent.unwrap().success());
    let logs: Vec<_> = logs.collect();
    assert!(server.0.wait().unwrap().success(), "{logs:#?}");
    let with_message = |message: &str| -> Vec<&Value> {
        let records = logs.iter();
        records
            .filter(|record| record["message"] == message)
            .collect()
    };

    let calls = with_message("call completed");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["request_id"], "req-1");
    assert_eq!(
        calls[0]["rpc_method"],
        "widget.v1.WidgetService/CreateWidget"
    );
    assert_eq!(calls[0]["rpc_status"], "OK");
    let [record] = with_message("audit event")[..] else {
        panic!("only the write is audited: {logs:#?}");
    };
    assert_eq!(record["stream"], "audit");
    assert_eq!(record["source"], "127.0.0.1");
    assert_eq!(record["actor"], "local-dev");
    assert_eq!(record["action"], "widget.v1.WidgetService/CreateWidget");
    assert_eq!(record["resource"], "w1");
    assert_eq!(record["result"], "success");
    assert_eq!(record["request_id"], "req-1");
    assert!(!format!("{logs:?}").contains("Private name"));
}
