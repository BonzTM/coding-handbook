//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`], whose types rule out missing or
//! contradictory settings.

mod auth;
mod environment;
mod parse;
mod shutdown;
mod telemetry;
mod tls;

use std::{
    net::{IpAddr, SocketAddr},
    num::NonZeroUsize,
    str::FromStr,
    time::Duration,
};

use anyhow::ensure;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use ipnet::IpNet;

pub(crate) use self::auth::trusted;
use self::{auth::AuthArgs, parse::duration, tls::TlsArgs};
pub use self::{
    auth::{AuthConfig, KeySource, TokenConfig},
    environment::Environment,
    shutdown::ShutdownConfig,
    telemetry::{LogFormat, TelemetryConfig},
    tls::TlsConfig,
};
use crate::source::network;

/// Command line of the service.
#[derive(Debug, Parser)]
#[command(name = "examplegrpc", version = crate::VERSION, about)]
pub struct Cli {
    /// Command to run. Defaults to `serve`.
    #[command(subcommand)]
    pub(crate) command: Option<Command>,
    /// Deployment environment. Only `development` and `test` allow an unsafe mode.
    #[arg(long, env = "APP_ENV", default_value = "production", value_parser = Environment::from_str)]
    app_env: Environment,
    /// Listen address of gRPC and of the probes.
    #[arg(long, env = "HTTP_HOST", default_value = "0.0.0.0")]
    http_host: IpAddr,
    /// Listen port of the probes.
    #[arg(long, env = "HTTP_PORT", default_value = "8080")]
    http_port: u16,
    /// Listen port of gRPC.
    #[arg(long, env = "GRPC_PORT", default_value = "9090")]
    grpc_port: u16,
    /// Longest time a call may run. A shorter client deadline wins.
    #[arg(long, env = "GRPC_CALL_TIMEOUT", default_value = "10s", value_parser = duration)]
    grpc_call_timeout: Duration,
    /// Largest accepted request message, in bytes.
    #[arg(long, env = "GRPC_MAX_MESSAGE_BYTES", default_value = "1048576")]
    grpc_max_message_bytes: NonZeroUsize,
    /// Largest number of open connections. More clients wait.
    #[arg(long, env = "GRPC_MAX_CONNECTIONS", default_value = "1024")]
    grpc_max_connections: NonZeroUsize,
    /// Largest number of calls in progress. The server refuses more.
    #[arg(long, env = "GRPC_MAX_CONCURRENT_CALLS", default_value = "1000")]
    grpc_max_concurrent_calls: NonZeroUsize,
    /// Serve the reflection API, which publishes the contract to any client.
    #[arg(long, env = "GRPC_REFLECTION", default_value_t = false)]
    grpc_reflection: bool,
    /// Networks of the proxies in front, such as `10.0.0.0/8`. Audit records take
    /// the client address from `X-Forwarded-For` only when one of them sent it.
    #[arg(long, env = "HTTP_TRUSTED_PROXIES", value_delimiter = ',', value_parser = network)]
    http_trusted_proxies: Vec<IpNet>,
    #[command(flatten)]
    tls: TlsArgs,
    #[command(flatten)]
    auth: AuthArgs,
    #[command(flatten)]
    telemetry: TelemetryConfig,
    #[command(flatten)]
    shutdown: ShutdownConfig,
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
        let flags = ["examplegrpc"].iter().chain(flags);
        Self::from_arg_matches(&command.try_get_matches_from(flags)?)
    }
}

/// Work the process can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub(crate) enum Command {
    /// Serve gRPC until the process is told to stop.
    Serve,
    /// Validate the configuration, then exit.
    CheckConfig,
    /// Check the service in this container, then exit.
    Healthcheck,
}

impl Cli {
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
    /// gRPC server settings.
    pub grpc: GrpcConfig,
    /// How callers are identified.
    pub auth: AuthConfig,
    /// Listen address of the probes.
    pub probe_addr: SocketAddr,
    /// Log and trace settings.
    pub telemetry: TelemetryConfig,
    /// Time budgets of a stop.
    pub shutdown: ShutdownConfig,
}

/// gRPC server settings.
#[derive(Debug, Clone)]
pub struct GrpcConfig {
    /// Listen address.
    pub addr: SocketAddr,
    /// Longest time a call may run.
    pub call_timeout: Duration,
    /// Largest accepted request message, in bytes.
    pub max_message_bytes: NonZeroUsize,
    /// Largest number of open connections.
    pub max_connections: NonZeroUsize,
    /// Largest number of calls in progress.
    pub max_concurrent_calls: NonZeroUsize,
    /// Networks of the proxies in front.
    pub trusted_proxies: Vec<IpNet>,
    /// Whether to serve the reflection API.
    pub reflection: bool,
    /// Transport security. `None` serves plaintext.
    pub tls: Option<TlsConfig>,
}

impl TryFrom<Cli> for Config {
    type Error = anyhow::Error;

    fn try_from(cli: Cli) -> anyhow::Result<Self> {
        ensure!(
            cli.grpc_call_timeout < cli.shutdown.grace,
            "GRPC_CALL_TIMEOUT must be shorter than SHUTDOWN_GRACE"
        );
        Ok(Self {
            auth: cli.auth.validate(&cli.app_env)?,
            environment: cli.app_env,
            grpc: GrpcConfig {
                addr: SocketAddr::new(cli.http_host, cli.grpc_port),
                call_timeout: cli.grpc_call_timeout,
                max_message_bytes: cli.grpc_max_message_bytes,
                max_connections: cli.grpc_max_connections,
                max_concurrent_calls: cli.grpc_max_concurrent_calls,
                trusted_proxies: cli.http_trusted_proxies,
                reflection: cli.grpc_reflection,
                tls: cli.tls.validate()?,
            },
            probe_addr: SocketAddr::new(cli.http_host, cli.http_port),
            telemetry: cli.telemetry,
            shutdown: cli.shutdown,
        })
    }
}
