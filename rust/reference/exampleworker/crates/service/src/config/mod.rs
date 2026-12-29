//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`].

mod database;
mod environment;
mod parse;
mod secrets;
mod shutdown;
mod telemetry;

use std::{
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    path::PathBuf,
    str::FromStr,
    time::Duration,
};

use anyhow::{Context, ensure};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use secrecy::ExposeSecret;
use url::Url;

pub use self::{
    database::{DatabaseConfig, DatabaseLimits, LimitSource},
    environment::Environment,
    secrets::{Lookup, from_process},
    shutdown::ShutdownConfig,
    telemetry::{LogFormat, TelemetryConfig},
};
use self::{parse::duration, secrets::secret};
use crate::messaging::ATTEMPT_LIMIT;

/// Command line of the worker.
#[derive(Debug, Parser)]
#[command(
    name = "exampleworker",
    version = crate::VERSION,
    about,
    after_help = "Secrets come from the environment only:\n  PostgreSQL connection URL [env: DATABASE_URL]\n  NATS server URL           [env: NATS_URL]"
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
    /// Check the worker in this container, then exit.
    Healthcheck,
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
    nats: NatsArgs,
    /// Time between scans of an empty outbox.
    #[arg(long, env = "OUTBOX_INTERVAL", default_value = "1s", value_parser = duration)]
    outbox_interval: Duration,
    /// Largest number of messages published per batch.
    #[arg(long, env = "OUTBOX_BATCH", default_value = "100")]
    outbox_batch: NonZeroU32,
    #[command(flatten)]
    telemetry: TelemetryConfig,
    #[command(flatten)]
    shutdown: ShutdownConfig,
}

impl ConfigArgs {
    /// Returns the port of the probes. The health check needs no other setting.
    pub(crate) fn http_port(&self) -> u16 {
        self.http_port
    }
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
        ensure!(
            args.shutdown.grace > ATTEMPT_LIMIT,
            "SHUTDOWN_GRACE must be longer than an attempt, which can take {ATTEMPT_LIMIT:?}"
        );
        Ok(Self {
            nats: args.nats.validate(&args.app_env, environment)?,
            database: DatabaseConfig::load(args.limits, &args.app_env, environment)?,
            environment: args.app_env,
            probe_addr: SocketAddr::new(args.http_host, args.http_port),
            outbox_interval: args.outbox_interval,
            outbox_batch: args.outbox_batch,
            telemetry: args.telemetry,
            shutdown: args.shutdown,
        })
    }
}

#[derive(Debug, Args)]
struct NatsArgs {
    /// File with the NATS user credentials.
    #[arg(long = "nats-credentials-file", env = "NATS_CREDENTIALS_FILE")]
    credentials_file: Option<PathBuf>,
    /// Stream that holds the events.
    #[arg(long = "nats-stream", env = "NATS_STREAM", default_value = "events")]
    stream: String,
    /// Durable consumer of this service. Every replica uses the same name.
    #[arg(
        long = "nats-consumer",
        env = "NATS_CONSUMER",
        default_value = "catalog"
    )]
    consumer: String,
}

/// Broker settings.
#[derive(Debug, Clone)]
pub struct NatsConfig {
    /// Server URL. It holds no credentials.
    pub url: Url,
    /// File with the NATS user credentials.
    pub credentials_file: Option<PathBuf>,
    /// Stream that holds the events.
    pub stream: String,
    /// Durable consumer of this service.
    pub consumer: String,
}

impl NatsArgs {
    /// An address appears in logs and errors, so it must not hold a password.
    /// The operator can still write one, so no error quotes the value.
    fn validate(self, app: &Environment, environment: Lookup<'_>) -> anyhow::Result<NatsConfig> {
        let url = secret(environment, "NATS_URL")?;
        let url: Option<Url> = url.expose_secret().parse().ok();
        let url = url.context("NATS_URL is not a valid URL")?;
        ensure!(
            url.username().is_empty() && url.password().is_none(),
            "NATS_URL must not contain credentials; use NATS_CREDENTIALS_FILE"
        );
        if url.scheme() != "tls" {
            app.allow_unsafe("NATS_URL without the tls scheme")?;
        }
        Ok(NatsConfig {
            url,
            credentials_file: self.credentials_file,
            stream: self.stream,
            consumer: self.consumer,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATABASE: &str = "postgres://app:hunter2@db/app?sslmode=verify-full";

    fn load_with(flags: &[&str], nats: &str) -> anyhow::Result<Config> {
        let args = Cli::parse_flags(flags)?.args;
        let environment = |name: &str| {
            let value = if name == "NATS_URL" { nats } else { DATABASE };
            Some(value.to_owned())
        };
        Config::load(args, &environment)
    }

    fn load(flags: &[&str]) -> anyhow::Result<Config> {
        load_with(flags, "tls://broker:4222")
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

    /// An address appears in logs and errors.
    #[test]
    fn a_broker_address_holds_no_credentials() {
        for url in [
            "tls://worker:hunter2@broker:4222",
            "tls://hunter2@broker:4222",
            "tls://worker:hunter2@broker:port",
        ] {
            for environment in ["--app-env=test", "--app-env=production"] {
                let error = load_with(&[environment], url).unwrap_err();
                assert!(format!("{error:?}").contains("NATS_URL"), "{url}");
                assert!(!format!("{error:?}").contains("hunter2"), "{error:?}");
            }
        }
    }

    #[test]
    fn production_needs_tls_to_the_broker() {
        let plain = "nats://broker:4222";
        let error = load_with(&[], plain).unwrap_err().to_string();
        assert!(error.contains("NATS_URL without the tls scheme"), "{error}");
        assert!(load_with(&["--app-env=development"], plain).is_ok());
    }

    /// A stop must not interrupt an attempt.
    #[test]
    fn the_grace_period_covers_an_attempt() {
        assert!(load(&["--shutdown-grace=10s"]).is_err());
        assert!(load(&["--shutdown-grace=11s"]).is_ok());
    }
}
