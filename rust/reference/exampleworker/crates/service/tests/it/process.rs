//! The built binary from startup to drained exit.

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};

#[test]
fn demo_event_flows_through_and_sigterm_drains() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_exampleworker"))
        .env_clear()
        .env("PROBE_ADDR", "127.0.0.1:0")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut logs = BufReader::new(child.stdout.take().unwrap()).lines();
    let applied = logs
        .by_ref()
        .any(|line| line.unwrap().contains("event applied"));
    assert!(applied, "the demo event must reach the projection");

    let pid = child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    assert!(logs.any(|line| line.unwrap().contains("draining")));
    assert!(child.wait().unwrap().success());
}
