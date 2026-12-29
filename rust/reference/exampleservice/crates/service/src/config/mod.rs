//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`], whose types rule out missing or
//! contradictory settings.

mod auth;
mod database;
mod environment;
mod parse;
mod secrets;
mod shutdown;
mod telemetry;

use std::{
    net::{IpAddr, SocketAddr},
    num::NonZeroUsize,
    str::FromStr,
    time::Duration,
};

use anyhow::ensure;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use ipnet::IpNet;

pub(crate) use self::auth::trusted;
use self::{auth::AuthArgs, parse::duration};
pub use self::{
    auth::{AuthConfig, KeySource, TokenConfig},
    database::{DatabaseConfig, DatabaseLimits, LimitSource},
    environment::Environment,
    secrets::{Lookup, from_process},
    shutdown::ShutdownConfig,
    telemetry::{LogFormat, TelemetryConfig},
};
use crate::source::network;

/// Command line of the service.
#[derive(Debug, Parser)]
#[command(
    name = "exampleservice",
    version = crate::VERSION,
    about,
    after_help = "Secrets come from the environment only:\n  PostgreSQL connection URL [env: DATABASE_URL]"
)]
pub struct Cli {
    /// Command to run. Defaults to `serve`.
    #[command(subcommand)]
    pub command: Option<Command>,
    /// Settings shared by every command.
    #[command(flatten)]
    pub args: ConfigArgs,
}

impl Cli {
    /// Parses flags and ignores the environment, so that a variable of the
    /// developer cannot change a test.
    ///
    /// # Errors
    ///
    /// Fails like [`Parser::try_parse_from`].
    pub fn parse_flags(flags: &[&str]) -> clap::error::Result<Self> {
        let command = Self::command().mut_args(|arg| arg.env(None::<&str>));
        let flags = ["exampleservice"].iter().chain(flags);
        Self::from_arg_matches(&command.try_get_matches_from(flags)?)
    }
}

/// Work the process can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Serve HTTP until the process is told to stop.
    Serve,
    /// Apply database migrations, then exit.
    Migrate,
    /// Validate the configuration, then exit.
    CheckConfig,
    /// Check the service in this container, then exit.
    Healthcheck,
}

/// Settings as the operator wrote them.
#[derive(Debug, Args)]
pub struct ConfigArgs {
    /// Deployment environment. Only `development` and `test` allow an unsafe mode.
    #[arg(long, env = "APP_ENV", default_value = "production", value_parser = Environment::from_str)]
    app_env: Environment,
    #[command(flatten)]
    http: HttpConfig,
    #[command(flatten)]
    storage: StorageArgs,
    #[command(flatten)]
    auth: AuthArgs,
    #[command(flatten)]
    telemetry: TelemetryConfig,
    #[command(flatten)]
    shutdown: ShutdownConfig,
}

impl ConfigArgs {
    /// Returns the listen port. The health check needs no other setting.
    pub(crate) fn http_port(&self) -> u16 {
        self.http.port
    }
}

/// Validated settings.
#[derive(Debug)]
pub struct Config {
    /// Deployment environment.
    pub environment: Environment,
    /// HTTP listener settings.
    pub http: HttpConfig,
    /// Where widgets are stored.
    pub storage: StorageConfig,
    /// How callers are identified.
    pub auth: AuthConfig,
    /// Log and trace settings.
    pub telemetry: TelemetryConfig,
    /// Time budgets of a stop.
    pub shutdown: ShutdownConfig,
}

impl Config {
    /// Checks the settings together and reads the secrets.
    ///
    /// # Errors
    ///
    /// Names the setting that is missing, malformed, or not allowed.
    pub fn load(args: ConfigArgs, environment: Lookup<'_>) -> anyhow::Result<Self> {
        args.http.check(args.shutdown.grace)?;
        let storage = args.storage.validate(&args.app_env, environment)?;
        if let StorageConfig::Postgres(database) = &storage {
            ensure!(
                database.limits.acquire_timeout < args.http.request_timeout,
                "DB_ACQUIRE_TIMEOUT must be shorter than HTTP_REQUEST_TIMEOUT"
            );
        }
        Ok(Self {
            storage,
            auth: args.auth.validate(&args.app_env)?,
            environment: args.app_env,
            http: args.http,
            telemetry: args.telemetry,
            shutdown: args.shutdown,
        })
    }
}

/// Settings of the `migrate` command. It needs no identity settings.
#[derive(Debug)]
pub(crate) struct MigrationConfig {
    pub(crate) environment: Environment,
    pub(crate) database: DatabaseConfig,
    pub(crate) telemetry: TelemetryConfig,
    pub(crate) shutdown: ShutdownConfig,
}

impl MigrationConfig {
    pub(crate) fn load(args: ConfigArgs, environment: Lookup<'_>) -> anyhow::Result<Self> {
        Ok(Self {
            database: DatabaseConfig::load(args.storage.limits, &args.app_env, environment)?,
            environment: args.app_env,
            telemetry: args.telemetry,
            shutdown: args.shutdown,
        })
    }
}

/// HTTP listener settings.
#[derive(Debug, Clone, Args)]
pub struct HttpConfig {
    /// Listen address.
    #[arg(long = "http-host", env = "HTTP_HOST", default_value = "0.0.0.0")]
    pub host: IpAddr,
    /// Listen port.
    #[arg(long = "http-port", env = "HTTP_PORT", default_value = "8080")]
    pub port: u16,
    /// Time allowed to receive the request head.
    #[arg(long = "http-header-timeout", env = "HTTP_HEADER_TIMEOUT", default_value = "5s", value_parser = duration)]
    pub header_timeout: Duration,
    /// Time an open connection may wait for its next request. Keep it above the
    /// idle timeout of the proxy in front.
    #[arg(long = "http-idle-timeout", env = "HTTP_IDLE_TIMEOUT", default_value = "120s", value_parser = duration)]
    pub idle_timeout: Duration,
    /// Time allowed to produce a response.
    #[arg(long = "http-request-timeout", env = "HTTP_REQUEST_TIMEOUT", default_value = "10s", value_parser = duration)]
    pub request_timeout: Duration,
    /// Largest accepted request body, in bytes.
    #[arg(
        long = "http-max-body-bytes",
        env = "HTTP_MAX_BODY_BYTES",
        default_value = "1048576"
    )]
    pub max_body_bytes: NonZeroUsize,
    /// Largest number of open connections. More clients wait in the backlog.
    #[arg(
        long = "http-max-connections",
        env = "HTTP_MAX_CONNECTIONS",
        default_value = "1024"
    )]
    pub max_connections: NonZeroUsize,
    /// Largest number of requests in progress. The service rejects more with 503.
    #[arg(
        long = "http-max-concurrent-requests",
        env = "HTTP_MAX_CONCURRENT_REQUESTS",
        default_value = "1000"
    )]
    pub max_concurrent_requests: NonZeroUsize,
    /// Networks of the proxies in front, such as `10.0.0.0/8`. Audit records take
    /// the client address from `X-Forwarded-For` only when one of them sent it.
    #[arg(
        long = "http-trusted-proxies",
        env = "HTTP_TRUSTED_PROXIES",
        value_delimiter = ',',
        value_parser = network
    )]
    pub trusted_proxies: Vec<IpNet>,
}

impl HttpConfig {
    /// Returns the listen address.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        SocketAddr::new(self.host, self.port)
    }

    fn check(&self, grace: Duration) -> anyhow::Result<()> {
        ensure!(
            self.request_timeout < grace,
            "HTTP_REQUEST_TIMEOUT must be shorter than SHUTDOWN_GRACE"
        );
        ensure!(
            self.idle_timeout >= self.header_timeout,
            "HTTP_IDLE_TIMEOUT must not be shorter than HTTP_HEADER_TIMEOUT"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum StorageKind {
    Postgres,
    Memory,
}

#[derive(Debug, Args)]
struct StorageArgs {
    /// Storage engine. `memory` loses all data on exit.
    #[arg(long, env = "STORAGE", value_enum, default_value = "postgres")]
    storage: StorageKind,
    #[command(flatten)]
    limits: DatabaseLimits,
}

/// Where widgets are stored.
#[derive(Debug)]
pub enum StorageConfig {
    /// Process memory.
    Memory,
    /// `PostgreSQL`.
    Postgres(Box<DatabaseConfig>),
}

impl StorageArgs {
    fn validate(self, app: &Environment, environment: Lookup<'_>) -> anyhow::Result<StorageConfig> {
        match self.storage {
            StorageKind::Memory => {
                app.allow_unsafe("STORAGE=memory")?;
                Ok(StorageConfig::Memory)
            }
            StorageKind::Postgres => {
                let database = DatabaseConfig::load(self.limits, app, environment)?;
                Ok(StorageConfig::Postgres(Box::new(database)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "postgres://app:hunter2@db/app";
    const LOCAL: [&str; 3] = ["--app-env=test", "--storage=memory", "--auth-enabled=false"];
    const TOKENS: [&str; 4] = [
        "--app-env=test",
        "--storage=memory",
        "--auth-issuer=https://issuer.test/realm/",
        "--auth-audience=widgets",
    ];

    fn load(flags: &[&str], database_url: &str) -> anyhow::Result<Config> {
        let environment = |_: &str| Some(database_url.to_owned());
        Config::load(Cli::parse_flags(flags)?.args, &environment)
    }

    #[test]
    fn debug_output_hides_the_database_url() {
        let config = load(&["--app-env=test", "--auth-enabled=false"], URL).unwrap();
        assert!(!format!("{config:?}").contains("hunter2"));
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        for bad in [
            "--db-max-connections=0",
            "--otel-traces-sampler-arg=1.5",
            "--http-host=nowhere",
            "--log-level=app=loud",
            "--http-idle-timeout=1s",
            "--http-trusted-proxies=*",
            "--http-trusted-proxies=10.0.0.0/8,0.0.0.0/0",
        ] {
            let flags = [&LOCAL[..], &[bad]].concat();
            assert!(load(&flags, "").is_err(), "{bad} must be rejected");
        }
        assert!(load(&LOCAL, "").is_ok());
    }

    /// The inner limit must end first, because it gives the more exact error.
    #[test]
    fn limits_must_nest() {
        for bad in [
            "--db-lock-timeout=5s",
            "--db-acquire-timeout=10s",
            "--http-request-timeout=15s",
        ] {
            let error = load(&["--app-env=test", "--auth-enabled=false", bad], URL);
            let error = error.unwrap_err().to_string();
            assert!(error.contains("must be shorter than"), "{bad}: {error}");
        }
    }

    /// Every unsafe mode needs an environment that allows it.
    #[test]
    fn production_rejects_unsafe_modes() {
        let verified = format!("{URL}?sslmode=verify-full");
        let auth = &TOKENS[2..];
        for (extra, url, expected) in [
            (&["--auth-enabled=false"][..], &verified, "AUTH_ENABLED"),
            (&["--storage=memory"], &verified, "STORAGE=memory"),
            (&[], &URL.to_owned(), "sslmode=verify-full"),
            (&[], &format!("{URL}?sslmode=require"), "sslmode"),
        ] {
            let error = load(&[auth, extra].concat(), url).unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
            assert!(error.contains("APP_ENV"), "{error}");
        }
        assert!(load(auth, &verified).is_ok());
    }

    /// Whoever can change the keys can sign any token.
    #[test]
    fn signing_keys_need_tls_outside_development() {
        let verified = format!("{URL}?sslmode=verify-full");
        for (environment, url, accepted) in [
            ("production", "https://issuer.test/keys", true),
            ("production", "http://127.0.0.1:9000/keys", false),
            ("production", "http://issuer.test/keys", false),
            ("development", "http://identity:8090/keys", true),
            ("development", "file:///keys", false),
        ] {
            let flags = [
                &format!("--app-env={environment}"),
                &format!("--auth-jwks-url={url}"),
                "--auth-issuer=https://issuer.test",
                "--auth-audience=widgets",
            ];
            let loaded = load(&flags, &verified);
            assert_eq!(loaded.is_ok(), accepted, "{environment} {url}");
        }
    }

    #[test]
    fn keys_are_discovered_from_the_issuer() {
        let AuthConfig::Tokens(tokens) = load(&TOKENS, "").unwrap().auth else {
            panic!("tokens are on by default");
        };
        let KeySource::Discovery(url) = tokens.keys else {
            panic!("no key set URL was given");
        };
        let expected = "https://issuer.test/realm/.well-known/openid-configuration";
        assert_eq!(url.as_str(), expected);
    }

    #[test]
    fn missing_settings_are_named() {
        for (flags, expected) in [
            (
                &["--app-env=test", "--auth-enabled=false"][..],
                "DATABASE_URL",
            ),
            (&["--app-env=test", "--storage=memory"], "AUTH_ISSUER"),
            (&TOKENS[..3], "AUTH_AUDIENCE"),
        ] {
            let error = load(flags, "").unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
        }
    }
}
