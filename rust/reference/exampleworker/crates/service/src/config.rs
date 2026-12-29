//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`].

use std::{fmt, net::SocketAddr, num::NonZeroU32, path::PathBuf, str::FromStr, time::Duration};

use anyhow::Context;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use jiff::SignedDuration;
use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::PgConnectOptions;
use tracing_subscriber::EnvFilter;
use url::Url;

use crate::environment::Environment;

/// Command line of the worker.
#[derive(Debug, Parser)]
#[command(name = "exampleworker", version = crate::VERSION, about)]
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
        let flags = ["exampleworker"].iter().chain(flags);
        Self::from_arg_matches(&command.try_get_matches_from(flags)?)
    }
}

/// Work the process can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Consume events and relay the outbox until the process is told to stop.
    Serve,
    /// Apply database migrations, create the stream and the consumer, then exit.
    Migrate,
    /// Publish parked messages again, oldest first, then exit.
    Redrive {
        /// Largest number of messages.
        limit: NonZeroU32,
    },
    /// Validate the configuration, then exit.
    CheckConfig,
}

/// Settings as the operator wrote them.
#[derive(Debug, Args)]
pub struct ConfigArgs {
    /// Deployment environment. Only `development` and `test` allow an unsafe mode.
    #[arg(long, env = "APP_ENV", default_value = "production", value_parser = Environment::from_str)]
    app_env: Environment,
    /// Listen address of the probe and metrics endpoints.
    #[arg(long, env = "PROBE_ADDR", default_value = "0.0.0.0:8080")]
    probe_addr: SocketAddr,
    /// `PostgreSQL` connection URL.
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: Option<SecretString>,
    #[command(flatten)]
    limits: DatabaseLimits,
    #[command(flatten)]
    nats: NatsConfig,
    /// Time between scans of an empty outbox.
    #[arg(long, env = "OUTBOX_INTERVAL", default_value = "1s", value_parser = duration)]
    outbox_interval: Duration,
    /// Largest number of messages published per batch.
    #[arg(long, env = "OUTBOX_BATCH", default_value = "100")]
    outbox_batch: NonZeroU32,
    #[command(flatten)]
    telemetry: TelemetryConfig,
    /// Time allowed for running work after a stop signal.
    #[arg(long, env = "SHUTDOWN_GRACE", default_value = "15s", value_parser = duration)]
    shutdown_grace: Duration,
}

/// Validated settings.
#[derive(Debug)]
pub struct Config {
    /// Deployment environment.
    pub environment: Environment,
    /// Listen address of the probe and metrics endpoints.
    pub probe_addr: SocketAddr,
    /// `PostgreSQL` settings.
    pub database: DatabaseConfig,
    /// Broker settings.
    pub nats: NatsConfig,
    /// Time between scans of an empty outbox.
    pub outbox_interval: Duration,
    /// Largest number of messages published per batch.
    pub outbox_batch: NonZeroU32,
    /// Log and trace settings.
    pub telemetry: TelemetryConfig,
    /// Time allowed for running work after a stop signal.
    pub shutdown_grace: Duration,
}

impl TryFrom<ConfigArgs> for Config {
    type Error = anyhow::Error;

    fn try_from(args: ConfigArgs) -> anyhow::Result<Self> {
        let url = args.database_url.context("DATABASE_URL is required")?;
        Ok(Self {
            environment: args.app_env,
            probe_addr: args.probe_addr,
            database: DatabaseConfig {
                server: database_server(&url)?,
                limits: args.limits,
            },
            nats: args.nats,
            outbox_interval: args.outbox_interval,
            outbox_batch: args.outbox_batch,
            telemetry: args.telemetry,
            shutdown_grace: args.shutdown_grace,
        })
    }
}

/// Broker settings.
#[derive(Debug, Clone, Args)]
pub struct NatsConfig {
    /// Server URL. Use the `tls` scheme in production.
    #[arg(
        id = "nats_url",
        long = "nats-url",
        env = "NATS_URL",
        default_value = "tls://localhost:4222"
    )]
    pub url: Url,
    /// File with the NATS user credentials.
    #[arg(long = "nats-credentials-file", env = "NATS_CREDENTIALS_FILE")]
    pub credentials_file: Option<PathBuf>,
    /// Stream that holds the events.
    #[arg(long = "nats-stream", env = "NATS_STREAM", default_value = "events")]
    pub stream: String,
    /// Durable consumer of this service. Every replica uses the same name.
    #[arg(
        long = "nats-consumer",
        env = "NATS_CONSUMER",
        default_value = "catalog"
    )]
    pub consumer: String,
}

/// `PostgreSQL` settings.
#[derive(Clone)]
pub struct DatabaseConfig {
    /// Server address and credentials.
    pub server: PgConnectOptions,
    /// Pool and session limits.
    pub limits: DatabaseLimits,
}

impl fmt::Debug for DatabaseConfig {
    // `PgConnectOptions` prints the password, so leave it out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseConfig")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

/// Who sets the statement and lock limits of a database session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LimitSource {
    /// This process, when it opens a connection.
    Connection,
    /// The database role. `PgBouncer` rejects limits from a client.
    Role,
}

/// Pool and session limits.
#[derive(Debug, Clone, Args)]
pub struct DatabaseLimits {
    /// Largest number of connections this process opens.
    // Clap ids default to the field name and must be unique across groups.
    #[arg(
        id = "db_max_connections",
        long = "db-max-connections",
        env = "DB_MAX_CONNECTIONS",
        default_value = "10"
    )]
    pub max_connections: NonZeroU32,
    /// Time allowed to obtain a connection from the pool.
    #[arg(long = "db-acquire-timeout", env = "DB_ACQUIRE_TIMEOUT", default_value = "3s", value_parser = duration)]
    pub acquire_timeout: Duration,
    /// Age at which a connection is replaced.
    #[arg(long = "db-max-lifetime", env = "DB_MAX_LIFETIME", default_value = "30m", value_parser = duration)]
    pub max_lifetime: Duration,
    /// Time the server allows one statement to run.
    #[arg(long = "db-statement-timeout", env = "DB_STATEMENT_TIMEOUT", default_value = "5s", value_parser = duration)]
    pub statement_timeout: Duration,
    /// Time the server allows a statement to wait for a lock.
    #[arg(long = "db-lock-timeout", env = "DB_LOCK_TIMEOUT", default_value = "2s", value_parser = duration)]
    pub lock_timeout: Duration,
    /// Who sets the two limits above. Use `role` behind `PgBouncer`.
    #[arg(
        long = "db-limits-from",
        env = "DB_LIMITS_FROM",
        value_enum,
        default_value = "connection"
    )]
    pub source: LimitSource,
}

/// Log output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogFormat {
    /// One JSON object per line.
    Json,
    /// Text for a terminal.
    Text,
}

/// Log and trace settings.
#[derive(Debug, Clone, Args)]
pub struct TelemetryConfig {
    /// Log filter in `tracing` directive syntax.
    // Without a parser, clap uses `From`, which drops directives it cannot read.
    #[arg(long, env = "RUST_LOG", default_value = "info", value_parser = EnvFilter::from_str)]
    pub log_filter: EnvFilter,
    /// Log output format.
    #[arg(long, env = "LOG_FORMAT", value_enum, default_value = "json")]
    pub log_format: LogFormat,
    /// OTLP/HTTP collector base URL. Traces are not exported when unset.
    #[arg(long, env = "OTEL_EXPORTER_OTLP_ENDPOINT")]
    pub otlp_endpoint: Option<Url>,
    /// Share of new traces to record, from 0 to 1.
    #[arg(long, env = "TRACE_SAMPLE_RATIO", default_value = "1.0", value_parser = ratio)]
    pub trace_sample_ratio: f64,
}

// Not a clap value parser, because clap quotes the rejected value. The error
// of `PgConnectOptions` can also quote the URL, so drop it.
fn database_server(url: &SecretString) -> anyhow::Result<PgConnectOptions> {
    PgConnectOptions::from_str(url.expose_secret())
        .ok()
        .context("DATABASE_URL is not a valid PostgreSQL URL")
}

fn duration(raw: &str) -> Result<Duration, String> {
    let parsed = SignedDuration::from_str(raw).map_err(|error| error.to_string())?;
    match Duration::try_from(parsed) {
        Ok(duration) if !duration.is_zero() => Ok(duration),
        _ => Err("must be greater than zero".to_owned()),
    }
}

fn ratio(raw: &str) -> Result<f64, String> {
    match raw.parse() {
        Ok(ratio) if (0.0..=1.0).contains(&ratio) => Ok(ratio),
        _ => Err("must be a number from 0 to 1".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> anyhow::Result<Config> {
        Config::try_from(Cli::parse_flags(args)?.args)
    }

    #[test]
    fn a_database_is_required_and_its_password_is_hidden() {
        let error = parse(&[]).unwrap_err();
        assert!(error.to_string().contains("DATABASE_URL is required"));
        let config = parse(&["--database-url=postgres://app:hunter2@db/app"]).unwrap();
        assert!(!format!("{config:?}").contains("hunter2"));
    }

    #[test]
    fn a_log_filter_with_a_typo_is_rejected() {
        let url = "--database-url=postgres://db/app";
        assert!(parse(&[url, "--log-filter=app=debug"]).is_ok());
        assert!(parse(&[url, "--log-filter=app=loud"]).is_err());
    }
}
