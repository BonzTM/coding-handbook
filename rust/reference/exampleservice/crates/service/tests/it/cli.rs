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

const LOCAL: [(&str, &str); 3] = [
    ("APP_ENV", "test"),
    ("STORAGE", "memory"),
    ("AUTH_ENABLED", "false"),
];

#[test]
fn defaults_refuse_to_start_without_a_database_and_an_issuer() {
    let no_database = run(
        &["check-config"],
        &[("APP_ENV", "test"), ("AUTH_ENABLED", "false")],
    );
    assert!(!no_database.status.success());
    assert!(stderr(&no_database).contains("DATABASE_URL is required"));

    let no_issuer = run(&["check-config"], &LOCAL[..2]);
    assert!(!no_issuer.status.success());
    assert!(stderr(&no_issuer).contains("AUTH_ISSUER is required"));
}

#[test]
fn production_refuses_to_start_without_authentication() {
    let database = ("DATABASE_URL", "postgres://db/app?sslmode=verify-full");
    for environment in [None, Some("production"), Some("staging")] {
        let mut env = vec![database, ("AUTH_ENABLED", "false")];
        env.extend(environment.map(|name| ("APP_ENV", name)));
        let output = run(&[], &env);
        assert_eq!(output.status.code(), Some(1), "{environment:?}");
        assert!(stderr(&output).contains("AUTH_ENABLED=false is allowed only"));
    }
    assert!(run(&["check-config"], &LOCAL).status.success());
}

/// A new developer copies the file. It must start a program.
#[test]
fn the_example_settings_are_valid() {
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let example = std::fs::read_to_string(format!("{folder}/../../.env.example")).unwrap();
    let lines = example.lines().filter(|line| !line.starts_with('#'));
    let env: Vec<_> = lines.filter_map(|line| line.split_once('=')).collect();
    let output = run(&["check-config"], &env);
    assert!(output.status.success(), "{}", stderr(&output));
}

/// Cargo does not notice a new migration without the build script.
#[test]
fn every_migration_is_in_the_binary() {
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let files = std::fs::read_dir(format!("{folder}/migrations")).unwrap();
    assert_eq!(sqlx::migrate!().iter().count(), files.count());
}

#[test]
fn flags_override_the_environment() {
    let env = [&LOCAL[..], &[("SHUTDOWN_GRACE", "soon")]].concat();
    let from_env = run(&["check-config"], &env);
    assert!(stderr(&from_env).contains("--shutdown-grace"));

    let from_flag = run(&["--shutdown-grace=20s", "check-config"], &env);
    assert!(from_flag.status.success(), "{}", stderr(&from_flag));
}

#[test]
fn an_unusable_database_url_is_not_echoed() {
    let env = [
        ("DATABASE_URL", "not a url hunter2"),
        ("APP_ENV", "test"),
        ("AUTH_ENABLED", "false"),
    ];
    for command in ["check-config", "migrate"] {
        let output = run(&[command], &env);
        assert!(!output.status.success());
        assert!(stderr(&output).contains("DATABASE_URL is not a valid"));
        assert!(!stderr(&output).contains("hunter2"));
    }
}

#[test]
fn secrets_have_no_flag_and_do_not_appear_in_help() {
    let url = "postgres://app:hunter2@db/app";
    let output = run(&["--help"], &[("DATABASE_URL", url)]);
    let help = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(!help.contains("hunter2"));
    assert!(help.contains("[env: DATABASE_URL"));

    let flag = format!("--database-url={url}");
    let rejected = run(&[&flag, "check-config"], &LOCAL);
    assert_eq!(rejected.status.code(), Some(2));
}
