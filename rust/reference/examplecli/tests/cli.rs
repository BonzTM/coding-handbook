//! The built command as a user runs it.

use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

const VALID: &str = "{\"id\":\"w1\",\"name\":\"One\"}\n";

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_examplecli"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap()
}

#[test]
fn valid_input_exits_zero_and_keeps_stderr_empty() {
    let output = run(&["list"], VALID);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "w1\tOne\n");
    assert_eq!(text(&output.stderr), "");
}

#[test]
fn invalid_records_exit_one_and_name_the_line() {
    let output = run(&["check", "--format=json"], &format!("{VALID}oops\n"));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), "{\"valid\":1,\"invalid\":1}\n");
    assert!(text(&output.stderr).starts_with("line 2: "));
}

#[test]
fn unreadable_file_and_bad_usage_exit_two() {
    let missing = run(&["check", "/nonexistent/widgets.jsonl"], "");
    assert_eq!(missing.status.code(), Some(2));
    assert!(text(&missing.stderr).contains("open /nonexistent/widgets.jsonl"));
    assert_eq!(run(&["check", "--unknown"], "").status.code(), Some(2));
}

#[test]
fn file_argument_is_read() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(VALID.as_bytes()).unwrap();
    let output = run(&["check", file.path().to_str().unwrap()], "");
    assert_eq!(text(&output.stdout), "1 valid, 0 invalid\n");
}

/// Runs a command after the readers of both output pipes have gone away.
fn exit_code_with_closed_pipes(command: &str, input: &str) -> Option<i32> {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(input.as_bytes()).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_examplecli"))
        .arg(command)
        .arg(file.path())
        .stdout(writer.try_clone().unwrap())
        .stderr(writer)
        .spawn()
        .unwrap();
    child.wait().unwrap().code()
}

#[test]
fn closed_pipes_do_not_hide_the_result() {
    // Larger than the output buffer, so `list` meets the closed pipe early.
    let valid = VALID.repeat(50_000);
    let invalid = format!("oops\n{valid}");
    for command in ["check", "list"] {
        assert_eq!(exit_code_with_closed_pipes(command, &valid), Some(0));
        assert_eq!(exit_code_with_closed_pipes(command, &invalid), Some(1));
    }
}
