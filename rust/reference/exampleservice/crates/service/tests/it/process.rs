//! The built binary from startup to drained exit.
//!
//! These tests read the real log and audit streams. In-process capture is
//! unreliable because `tracing` caches filter decisions for the whole process.

use std::{
    io::{BufRead, BufReader, Lines, Read, Write},
    net::TcpStream,
    process::{Child, ChildStdout, Command, Stdio},
};

use reqwest::{Client, StatusCode};
use serde_json::Value;

struct Service {
    child: Child,
    logs: Lines<BufReader<ChildStdout>>,
    url: String,
}

struct Exit {
    success: bool,
    logs: Vec<Value>,
    audit: Vec<Value>,
}

fn json_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<Value> {
    lines
        .into_iter()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

impl Service {
    fn start(extra: &[(&str, &str)]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_exampleservice"))
            .env_clear()
            .envs([
                ("APP_ENV", "test"),
                ("STORAGE", "memory"),
                ("AUTH_ENABLED", "false"),
            ])
            .envs([("HTTP_HOST", "127.0.0.1"), ("HTTP_PORT", "0")])
            .envs(extra.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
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

    /// Sends SIGTERM and collects everything the process wrote after startup.
    fn stop(mut self) -> Exit {
        let pid = self.child.id().to_string();
        assert!(
            Command::new("kill")
                .args(["-TERM", &pid])
                .status()
                .unwrap()
                .success()
        );
        let logs: Vec<_> = self.logs.by_ref().map(Result::unwrap).collect();
        let mut audit = String::new();
        let mut stderr = self.child.stderr.take().unwrap();
        stderr.read_to_string(&mut audit).unwrap();
        Exit {
            success: self.child.wait().unwrap().success(),
            logs: json_lines(logs.iter().map(String::as_str)),
            audit: json_lines(audit.lines()),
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
        .json(&serde_json::json!({ "id": "w1", "name": "Private name" }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let missing = client.get(format!("{}/widgets/absent", service.url));
    assert_eq!(
        missing.send().await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
    // An idle keep-alive connection must not hold up the drain.
    let exit = service.stop();
    assert!(exit.success);

    let access: Vec<_> = exit
        .logs
        .iter()
        .filter(|record| record["message"] == "request completed")
        .collect();
    assert_eq!(access.len(), 2);
    assert_eq!(access[0]["span"]["request_id"], "req-1");
    assert_eq!(access[1]["span"]["http.route"], "/widgets/{id}");
    assert_eq!(access[1]["status"], 404);

    let [record] = &exit.audit[..] else {
        panic!("only the write is audited: {:?}", exit.audit);
    };
    assert_eq!(record["actor"], "local-dev");
    assert_eq!(record["action"], "POST /widgets");
    assert_eq!(record["resource"], "/widgets/w1");
    assert_eq!(record["outcome"], "succeeded");
    assert_eq!(record["request_id"], "req-1");
    assert!(!record.to_string().contains("Private name"));
}

#[test]
fn a_write_that_is_cut_short_is_audited_as_unknown() {
    let service = Service::start(&[
        ("HTTP_REQUEST_TIMEOUT", "100ms"),
        // Audit records ignore the log filter. Startup needs the address line.
        ("LOG_LEVEL", "warn,exampleservice=info"),
    ]);
    let mut stream = TcpStream::connect(service.url.trim_start_matches("http://")).unwrap();
    // The body never arrives, so the request timeout ends the request.
    let head = "POST /widgets HTTP/1.1\r\nhost: test\r\ncontent-type: application/json\r\n\
                idempotency-key: k1\r\ncontent-length: 10\r\nconnection: close\r\n\r\n";
    stream.write_all(head.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 503"), "{response}");

    let exit = service.stop();
    let [record] = &exit.audit[..] else {
        panic!("the write must be audited: {:?}", exit.audit);
    };
    assert_eq!(record["outcome"], "unknown");
    assert_eq!(record["action"], "POST /widgets");
}
