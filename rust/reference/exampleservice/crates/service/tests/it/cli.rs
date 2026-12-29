//! Startup behavior of the built binary.

use std::process::{Command, Output};

fn run(args: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_exampleservice"))
        .env_clear()
        .envs(env.iter().copied())
        .args(args)
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const LOCAL: [(&str, &str); 2] = [("STORAGE", "memory"), ("AUTH_MODE", "local-dev")];

#[test]
fn defaults_refuse_to_start_without_a_database_and_an_issuer() {
    let no_database = run(&["check-config"], &[("AUTH_MODE", "local-dev")]);
    assert!(!no_database.status.success());
    assert!(stderr(&no_database).contains("DATABASE_URL is required"));

    let no_issuer = run(&["check-config"], &[("STORAGE", "memory")]);
    assert!(!no_issuer.status.success());
    assert!(stderr(&no_issuer).contains("AUTH_ISSUER is required"));
}

#[test]
fn flags_override_the_environment() {
    let env = [&LOCAL[..], &[("SHUTDOWN_GRACE", "soon")]].concat();
    let from_env = run(&["check-config"], &env);
    assert!(stderr(&from_env).contains("--shutdown-grace"));

    let from_flag = run(&["--shutdown-grace=5s", "check-config"], &env);
    assert!(from_flag.status.success(), "{}", stderr(&from_flag));
}

#[test]
fn an_unusable_database_url_is_not_echoed() {
    let env = [
        ("DATABASE_URL", "not a url hunter2"),
        ("AUTH_MODE", "local-dev"),
    ];
    for command in ["check-config", "migrate"] {
        let output = run(&[command], &env);
        assert!(!output.status.success());
        assert!(stderr(&output).contains("DATABASE_URL is not a valid"));
        assert!(!stderr(&output).contains("hunter2"));
    }
}

#[test]
fn help_hides_secret_values() {
    let output = run(
        &["--help"],
        &[("DATABASE_URL", "postgres://app:hunter2@db/app")],
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("hunter2"));
}
