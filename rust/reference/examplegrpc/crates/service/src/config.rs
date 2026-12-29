//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`], whose types rule out missing or
//! contradictory settings.

use std::{net::SocketAddr, num::NonZeroUsize, path::PathBuf, str::FromStr, time::Duration};

use anyhow::{Context, ensure};
use clap::{Args, Parser, ValueEnum};
use jiff::SignedDuration;
use secrecy::{ExposeSecret, SecretString};
use tracing_subscriber::EnvFilter;
use url::Url;

use crate::environment::Environment;

// 32 random characters are out of reach of online guessing.
const MIN_TOKEN_BYTES: usize = 32;

/// Command line of the service.
#[derive(Debug, Parser)]
#[command(name = "examplegrpc", version = crate::VERSION, about)]
pub struct Cli {
    /// Deployment environment. Only `development` and `test` allow an unsafe mode.
    #[arg(long, env = "APP_ENV", default_value = "production", value_parser = Environment::from_str)]
    app_env: Environment,
    /// gRPC listen address.
    #[arg(long, env = "GRPC_ADDR", default_value = "0.0.0.0:9090")]
    grpc_addr: SocketAddr,
    /// Longest time a call may run. A shorter client deadline wins.
    #[arg(long, env = "GRPC_CALL_TIMEOUT", default_value = "10s", value_parser = duration)]
    grpc_call_timeout: Duration,
    /// Largest accepted request message, in bytes.
    #[arg(long, env = "GRPC_MAX_MESSAGE_BYTES", default_value = "65536")]
    grpc_max_message_bytes: NonZeroUsize,
    /// Largest number of open connections. More clients wait.
    #[arg(long, env = "GRPC_MAX_CONNECTIONS", default_value = "1024")]
    grpc_max_connections: NonZeroUsize,
    /// Serve the reflection API, which publishes the contract to any client.
    #[arg(long, env = "GRPC_REFLECTION", default_value_t = false)]
    grpc_reflection: bool,
    /// Listen address of the probe and metrics endpoints.
    #[arg(long, env = "PROBE_ADDR", default_value = "0.0.0.0:8080")]
    probe_addr: SocketAddr,
    #[command(flatten)]
    tls: TlsArgs,
    /// How callers are identified. `local-dev` accepts every call.
    #[arg(long, env = "AUTH_MODE", value_enum, default_value = "token")]
    auth_mode: AuthMode,
    /// Bearer token that callers present. At least 32 characters.
    #[arg(long, env = "AUTH_TOKEN", hide_env_values = true)]
    auth_token: Option<SecretString>,
    #[command(flatten)]
    telemetry: TelemetryConfig,
    /// Time allowed for in-flight calls after a stop signal.
    #[arg(long, env = "SHUTDOWN_GRACE", default_value = "15s", value_parser = duration)]
    shutdown_grace: Duration,
}

/// Validated settings.
#[derive(Debug)]
pub struct Config {
    /// gRPC server settings.
    pub grpc: GrpcConfig,
    /// Listen address of the probe and metrics endpoints.
    pub probe_addr: SocketAddr,
    /// Log and trace settings.
    pub telemetry: TelemetryConfig,
    /// Time allowed for in-flight calls after a stop signal.
    pub shutdown_grace: Duration,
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
    /// Whether to serve the reflection API.
    pub reflection: bool,
    /// Transport security. `None` serves plaintext.
    pub tls: Option<TlsConfig>,
    /// How callers are identified.
    pub auth: AuthConfig,
}

impl TryFrom<Cli> for Config {
    type Error = anyhow::Error;

    fn try_from(cli: Cli) -> anyhow::Result<Self> {
        let auth = match cli.auth_mode {
            AuthMode::LocalDev => {
                cli.app_env.allow_unsafe("AUTH_MODE=local-dev")?;
                AuthConfig::LocalDev
            }
            AuthMode::Token => AuthConfig::Token(token(cli.auth_token)?),
        };
        Ok(Self {
            grpc: GrpcConfig {
                addr: cli.grpc_addr,
                call_timeout: cli.grpc_call_timeout,
                max_message_bytes: cli.grpc_max_message_bytes,
                max_connections: cli.grpc_max_connections,
                reflection: cli.grpc_reflection,
                tls: cli.tls.validate()?,
                auth,
            },
            probe_addr: cli.probe_addr,
            telemetry: cli.telemetry,
            shutdown_grace: cli.shutdown_grace,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum TlsMode {
    Mtls,
    Tls,
    Plaintext,
}

#[derive(Debug, Args)]
struct TlsArgs {
    /// Transport security. Use `plaintext` only behind a mesh or locally.
    #[arg(
        long = "tls-mode",
        env = "TLS_MODE",
        value_enum,
        default_value = "mtls"
    )]
    mode: TlsMode,
    /// PEM certificate chain of the server.
    #[arg(long = "tls-cert-file", env = "TLS_CERT_FILE")]
    cert_file: Option<PathBuf>,
    /// PEM private key of the server.
    #[arg(long = "tls-key-file", env = "TLS_KEY_FILE")]
    key_file: Option<PathBuf>,
    /// PEM bundle of the authorities that sign client certificates.
    #[arg(long = "tls-client-ca-file", env = "TLS_CLIENT_CA_FILE")]
    client_ca_file: Option<PathBuf>,
    /// Time allowed for a TLS handshake.
    #[arg(long = "tls-handshake-timeout", env = "TLS_HANDSHAKE_TIMEOUT", default_value = "5s", value_parser = duration)]
    handshake_timeout: Duration,
}

/// The server's TLS material and limits.
#[derive(Debug, Clone)]
pub struct TlsConfig {
    /// PEM certificate chain.
    pub cert_file: PathBuf,
    /// PEM private key.
    pub key_file: PathBuf,
    /// PEM client authorities. Present when clients must show a certificate.
    pub client_ca_file: Option<PathBuf>,
    /// Time allowed for a handshake.
    pub handshake_timeout: Duration,
}

impl TlsArgs {
    fn validate(self) -> anyhow::Result<Option<TlsConfig>> {
        if self.mode == TlsMode::Plaintext {
            return Ok(None);
        }
        let client_ca_file = match self.mode {
            TlsMode::Mtls => Some(
                self.client_ca_file
                    .context("TLS_CLIENT_CA_FILE is required when TLS_MODE=mtls")?,
            ),
            TlsMode::Tls | TlsMode::Plaintext => None,
        };
        Ok(Some(TlsConfig {
            cert_file: self
                .cert_file
                .context("TLS_CERT_FILE is required unless TLS_MODE=plaintext")?,
            key_file: self
                .key_file
                .context("TLS_KEY_FILE is required unless TLS_MODE=plaintext")?,
            client_ca_file,
            handshake_timeout: self.handshake_timeout,
        }))
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum AuthMode {
    Token,
    LocalDev,
}

/// How callers are identified.
#[derive(Debug, Clone)]
pub enum AuthConfig {
    /// Every call acts as one fixed local principal.
    LocalDev,
    /// Callers present this bearer token.
    Token(SecretString),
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

// Not a clap value parser, because clap quotes the rejected value.
fn token(value: Option<SecretString>) -> anyhow::Result<SecretString> {
    let token = value.context("AUTH_TOKEN is required unless AUTH_MODE=local-dev")?;
    ensure!(
        token.expose_secret().len() >= MIN_TOKEN_BYTES,
        "AUTH_TOKEN must have at least {MIN_TOKEN_BYTES} characters"
    );
    Ok(token)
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

    #[test]
    fn a_log_filter_with_a_typo_is_rejected() {
        assert!(Cli::try_parse_from(["examplegrpc", "--log-filter=app=debug"]).is_ok());
        assert!(Cli::try_parse_from(["examplegrpc", "--log-filter=app=loud"]).is_err());
    }
}
