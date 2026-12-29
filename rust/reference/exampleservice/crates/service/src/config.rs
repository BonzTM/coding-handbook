//! Configuration from flags and environment variables.
//!
//! Precedence is flag, then environment variable, then default. The raw
//! arguments convert once into [`Config`], whose types rule out missing or
//! contradictory settings.

use std::{fmt, net::SocketAddr, num::NonZeroU32, num::NonZeroUsize, str::FromStr, time::Duration};

use anyhow::{Context, bail, ensure};
use clap::{Args, Parser, Subcommand, ValueEnum};
use jiff::SignedDuration;
use reqwest::Url;
use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::PgConnectOptions;
use tracing_subscriber::EnvFilter;

use crate::environment::Environment;

/// Command line of the service.
#[derive(Debug, Parser)]
#[command(name = "exampleservice", version = crate::VERSION, about)]
pub struct Cli {
    /// Command to run. Defaults to `serve`.
    #[command(subcommand)]
    pub command: Option<Command>,
    /// Settings shared by every command.
    #[command(flatten)]
    pub args: ConfigArgs,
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
    /// How long a create request stays replayable.
    #[arg(long, env = "IDEMPOTENCY_TTL", default_value = "24h", value_parser = duration)]
    idempotency_ttl: Duration,
    /// Time allowed for in-flight work after a stop signal.
    #[arg(long, env = "SHUTDOWN_GRACE", default_value = "15s", value_parser = duration)]
    shutdown_grace: Duration,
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
    /// How long a create request stays replayable.
    pub idempotency_ttl: Duration,
    /// Time allowed for in-flight work after a stop signal.
    pub shutdown_grace: Duration,
}

impl TryFrom<ConfigArgs> for Config {
    type Error = anyhow::Error;

    fn try_from(args: ConfigArgs) -> anyhow::Result<Self> {
        let auth = args.auth.try_into()?;
        if matches!(auth, AuthConfig::LocalDev) {
            args.app_env.allow_unsafe("AUTH_MODE=local-dev")?;
        }
        Ok(Self {
            environment: args.app_env,
            http: args.http,
            storage: args.storage.try_into()?,
            auth,
            telemetry: args.telemetry,
            idempotency_ttl: args.idempotency_ttl,
            shutdown_grace: args.shutdown_grace,
        })
    }
}

/// Settings of the `migrate` command. It needs no identity settings.
#[derive(Debug)]
pub(crate) struct MigrationConfig {
    pub(crate) database: DatabaseConfig,
    pub(crate) telemetry: TelemetryConfig,
}

impl TryFrom<ConfigArgs> for MigrationConfig {
    type Error = anyhow::Error;

    fn try_from(args: ConfigArgs) -> anyhow::Result<Self> {
        let StorageConfig::Postgres(database) = args.storage.try_into()? else {
            bail!("migrate needs STORAGE=postgres");
        };
        Ok(Self {
            database: *database,
            telemetry: args.telemetry,
        })
    }
}

/// HTTP listener settings.
#[derive(Debug, Clone, Args)]
pub struct HttpConfig {
    /// Listen address.
    #[arg(long = "http-addr", env = "HTTP_ADDR", default_value = "0.0.0.0:8080")]
    pub addr: SocketAddr,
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
        default_value = "65536"
    )]
    pub max_body_bytes: NonZeroUsize,
    /// Largest number of open connections. More clients wait in the backlog.
    #[arg(
        long = "http-max-connections",
        env = "HTTP_MAX_CONNECTIONS",
        default_value = "1024"
    )]
    pub max_connections: NonZeroUsize,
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
    /// `PostgreSQL` connection URL. Read from the environment only in production.
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: Option<SecretString>,
    #[command(flatten)]
    limits: DatabaseLimits,
    /// Apply migrations before serving. For local development only.
    #[arg(long, env = "DB_MIGRATE_ON_STARTUP", default_value_t = false)]
    db_migrate_on_startup: bool,
}

/// Where widgets are stored.
#[derive(Debug)]
pub enum StorageConfig {
    /// Process memory.
    Memory,
    /// `PostgreSQL`.
    Postgres(Box<DatabaseConfig>),
}

/// `PostgreSQL` settings.
#[derive(Clone)]
pub struct DatabaseConfig {
    /// Server address and credentials.
    pub server: PgConnectOptions,
    /// Pool and session limits.
    pub limits: DatabaseLimits,
    /// Whether to apply migrations before serving.
    pub migrate_on_startup: bool,
}

impl fmt::Debug for DatabaseConfig {
    // `PgConnectOptions` prints the password, so leave it out.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseConfig")
            .field("limits", &self.limits)
            .field("migrate_on_startup", &self.migrate_on_startup)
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

impl TryFrom<StorageArgs> for StorageConfig {
    type Error = anyhow::Error;

    fn try_from(args: StorageArgs) -> anyhow::Result<Self> {
        match (args.storage, args.database_url) {
            (StorageKind::Memory, _) => Ok(Self::Memory),
            (StorageKind::Postgres, None) => {
                bail!("DATABASE_URL is required unless STORAGE=memory")
            }
            (StorageKind::Postgres, Some(url)) => Ok(Self::Postgres(Box::new(DatabaseConfig {
                server: database_server(&url)?,
                limits: args.limits,
                migrate_on_startup: args.db_migrate_on_startup,
            }))),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum AuthMode {
    Jwks,
    LocalDev,
}

#[derive(Debug, Args)]
struct AuthArgs {
    /// How callers are identified. `local-dev` accepts every request.
    #[arg(
        long = "auth-mode",
        env = "AUTH_MODE",
        value_enum,
        default_value = "jwks"
    )]
    mode: AuthMode,
    /// Required token issuer.
    #[arg(long = "auth-issuer", env = "AUTH_ISSUER")]
    issuer: Option<String>,
    /// Required token audience.
    #[arg(long = "auth-audience", env = "AUTH_AUDIENCE")]
    audience: Option<String>,
    /// URL of the issuer's JSON Web Key Set.
    #[arg(long = "auth-jwks-url", env = "AUTH_JWKS_URL")]
    jwks_url: Option<Url>,
}

/// How callers are identified.
#[derive(Debug, Clone)]
pub enum AuthConfig {
    /// Every request acts as one fixed local principal.
    LocalDev,
    /// Callers present a JWT signed by a key in the issuer's key set.
    Jwks(JwksConfig),
}

/// Token verification settings.
#[derive(Debug, Clone)]
pub struct JwksConfig {
    /// Required token issuer.
    pub issuer: String,
    /// Required token audience.
    pub audience: String,
    /// URL of the issuer's JSON Web Key Set.
    pub url: Url,
}

impl TryFrom<AuthArgs> for AuthConfig {
    type Error = anyhow::Error;

    fn try_from(args: AuthArgs) -> anyhow::Result<Self> {
        match args.mode {
            AuthMode::LocalDev => Ok(Self::LocalDev),
            AuthMode::Jwks => Ok(Self::Jwks(JwksConfig {
                issuer: required_text("AUTH_ISSUER", args.issuer)?,
                audience: required_text("AUTH_AUDIENCE", args.audience)?,
                url: key_set_url(required("AUTH_JWKS_URL", args.jwks_url)?)?,
            })),
        }
    }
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
    #[arg(
        long,
        env = "RUST_LOG",
        default_value = "info,sqlx::postgres::notice=warn",
        value_parser = EnvFilter::from_str
    )]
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

fn required<T>(key: &str, value: Option<T>) -> anyhow::Result<T> {
    value.with_context(|| format!("{key} is required unless AUTH_MODE=local-dev"))
}

/// An empty variable is a common deployment mistake, so it counts as missing.
fn required_text(key: &str, value: Option<String>) -> anyhow::Result<String> {
    required(key, value.filter(|text| !text.is_empty()))
}

/// Requires TLS, because whoever can change the keys can sign any token.
fn key_set_url(url: Url) -> anyhow::Result<Url> {
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ensure!(
        url.scheme() == "https" || (url.scheme() == "http" && loopback),
        "AUTH_JWKS_URL must use https"
    );
    Ok(url)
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
        let cli = Cli::try_parse_from([&["exampleservice"], args].concat())?;
        Config::try_from(cli.args)
    }

    #[test]
    fn durations_must_be_positive_and_carry_a_unit() {
        assert_eq!(duration("1m30s"), Ok(Duration::from_secs(90)));
        for raw in ["0s", "-5s", "5", "soon"] {
            assert!(duration(raw).is_err(), "{raw} must be rejected");
        }
    }

    #[test]
    fn debug_output_hides_the_database_url() {
        let config = parse(&[
            "--app-env=test",
            "--database-url=postgres://app:hunter2@db/app",
            "--auth-mode=local-dev",
        ])
        .unwrap();
        assert!(!format!("{config:?}").contains("hunter2"));
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        for bad in [
            "--db-max-connections=0",
            "--trace-sample-ratio=1.5",
            "--http-addr=nowhere",
            "--log-filter=app=loud",
        ] {
            let args = [
                bad,
                "--app-env=test",
                "--storage=memory",
                "--auth-mode=local-dev",
            ];
            assert!(parse(&args).is_err(), "{bad} must be rejected");
        }
    }

    #[test]
    fn signing_keys_are_only_loaded_over_tls() {
        for (url, accepted) in [
            ("https://issuer.test/keys", true),
            ("http://127.0.0.1:9000/keys", true),
            ("http://issuer.test/keys", false),
            ("file:///keys", false),
        ] {
            let url = format!("--auth-jwks-url={url}");
            let args = [
                "--storage=memory",
                "--auth-issuer=i",
                "--auth-audience=a",
                &url,
            ];
            assert_eq!(parse(&args).is_ok(), accepted, "{url}");
        }
    }

    #[test]
    fn empty_identity_settings_count_as_missing() {
        let error = parse(&[
            "--storage=memory",
            "--auth-issuer=",
            "--auth-audience=a",
            "--auth-jwks-url=https://issuer.test/keys",
        ])
        .unwrap_err();
        assert!(error.to_string().contains("AUTH_ISSUER"));
    }
}
