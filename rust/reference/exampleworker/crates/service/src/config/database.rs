//! Settings of the `PostgreSQL` pool and its sessions.

use std::{fmt, num::NonZeroU32, str::FromStr, time::Duration};

use anyhow::{Context, ensure};
use clap::{Args, ValueEnum};
use secrecy::ExposeSecret;
use sqlx::postgres::{PgConnectOptions, PgSslMode};

use super::{
    environment::Environment,
    parse::duration,
    secrets::{Lookup, secret},
};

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

impl DatabaseConfig {
    /// Reads `DATABASE_URL`. Outside development, the server must prove its
    /// identity. Other modes fall back to plaintext or accept any server.
    pub(super) fn load(
        limits: DatabaseLimits,
        app: &Environment,
        environment: Lookup<'_>,
    ) -> anyhow::Result<Self> {
        let url = secret(environment, "DATABASE_URL")?;
        // The error can quote the URL with its password, so drop it.
        let server = PgConnectOptions::from_str(url.expose_secret());
        let server = server
            .ok()
            .context("DATABASE_URL is not a valid PostgreSQL URL")?;
        if !matches!(server.get_ssl_mode(), PgSslMode::VerifyFull) {
            app.allow_unsafe("DATABASE_URL without sslmode=verify-full")?;
        }
        limits.check()?;
        Ok(Self { server, limits })
    }
}

impl DatabaseLimits {
    /// The inner limit must end first, because it gives the more exact error.
    fn check(&self) -> anyhow::Result<()> {
        ensure!(
            self.lock_timeout < self.statement_timeout,
            "DB_LOCK_TIMEOUT must be shorter than DB_STATEMENT_TIMEOUT"
        );
        Ok(())
    }
}
