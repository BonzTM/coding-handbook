//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`].

mod database;
mod environment;
mod parse;
mod secrets;
mod telemetry;

use std::{
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    path::PathBuf,
    str::FromStr,
    time::Duration,
};

use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use url::Url;

use self::parse::duration;
pub use self::{
    database::{DatabaseConfig, DatabaseLimits, LimitSource},
    environment::Environment,
    secrets::{Lookup, from_process},
    telemetry::{LogFormat, TelemetryConfig},
};

/// Command line of the worker.
#[derive(Debug, Parser)]
#[command(
    name = "exampleworker",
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
    /// Listen address of the probes.
    #[arg(long, env = "HTTP_HOST", default_value = "0.0.0.0")]
    http_host: IpAddr,
    /// Listen port of the probes.
    #[arg(long, env = "HTTP_PORT", default_value = "8080")]
    http_port: u16,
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
    /// Listen address of the probes.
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

impl Config {
    /// Checks the settings together and reads the secrets.
    ///
    /// # Errors
    ///
    /// Names the setting that is missing, malformed, or not allowed.
    pub fn load(args: ConfigArgs, environment: Lookup<'_>) -> anyhow::Result<Self> {
        Ok(Self {
            database: DatabaseConfig::load(args.limits, &args.app_env, environment)?,
            environment: args.app_env,
            probe_addr: SocketAddr::new(args.http_host, args.http_port),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn load(flags: &[&str]) -> anyhow::Result<Config> {
        let url = "postgres://app:hunter2@db/app?sslmode=verify-full";
        let args = Cli::parse_flags(flags)?.args;
        Config::load(args, &|_| Some(url.to_owned()))
    }

    #[test]
    fn debug_output_hides_the_database_password() {
        assert!(!format!("{:?}", load(&[]).unwrap()).contains("hunter2"));
    }

    #[test]
    fn a_log_filter_with_a_typo_is_rejected() {
        assert!(load(&["--log-level=app=debug"]).is_ok());
        assert!(load(&["--log-level=app=loud"]).is_err());
    }
}
