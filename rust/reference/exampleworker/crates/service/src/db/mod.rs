//! `PostgreSQL` pool, migrations, and the event store.

mod fault;
mod outbox;
mod pool_metrics;
mod redrive;
mod store;

use std::time::Duration;

use anyhow::{Context, ensure};
pub use fault::DbFault;
pub use pool_metrics::observe_pool;
pub use redrive::Redriven;
use sqlx::{
    Connection, PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
pub use store::PgStore;

use crate::config::{DatabaseConfig, DatabaseLimits, LimitSource};

/// Opens the pool and checks that the server answers and limits each session.
///
/// # Errors
///
/// Fails when the server cannot be reached, or when a session has no statement
/// or lock limit.
pub async fn connect(config: &DatabaseConfig) -> anyhow::Result<PgPool> {
    let limits = &config.limits;
    let options = match limits.source {
        LimitSource::Connection => with_limits(server(config), limits),
        LimitSource::Role => server(config),
    };
    let pool = PgPoolOptions::new()
        .max_connections(limits.max_connections.get())
        .acquire_timeout(limits.acquire_timeout)
        .max_lifetime(limits.max_lifetime)
        .connect_with(options)
        .await
        .map_err(DbFault::from)
        .context("connect to PostgreSQL")?;
    require_limits(&pool).await?;
    Ok(pool)
}

fn with_limits(options: PgConnectOptions, limits: &DatabaseLimits) -> PgConnectOptions {
    options.options([
        ("statement_timeout", milliseconds(limits.statement_timeout)),
        ("lock_timeout", milliseconds(limits.lock_timeout)),
    ])
}

/// A pooler can drop the limits without an error. A statement could then run
/// for ever and hold its connection.
async fn require_limits(pool: &PgPool) -> anyhow::Result<()> {
    let limits: (String, String) = sqlx::query_as(
        "SELECT current_setting('statement_timeout'), current_setting('lock_timeout')",
    )
    .fetch_one(pool)
    .await
    .map_err(DbFault::from)
    .context("read the limits of the database session")?;
    ensure!(
        limits.0 != "0" && limits.1 != "0",
        "the database session has no limits; run ALTER ROLE ... SET statement_timeout and lock_timeout"
    );
    Ok(())
}

/// Applies the embedded migrations. Concurrent callers wait for each other.
///
/// This opens its own connection without the service's statement and lock
/// limits. An index build can take minutes, and cancelling one leaves an
/// invalid index behind.
///
/// # Errors
///
/// Fails when the server cannot be reached, a migration fails, or an applied
/// migration was edited.
pub async fn migrate(config: &DatabaseConfig) -> anyhow::Result<()> {
    let mut connection = PgConnection::connect_with(&server(config))
        .await
        .map_err(DbFault::from)
        .context("connect to PostgreSQL")?;
    sqlx::migrate!()
        .run(&mut connection)
        .await
        .map_err(DbFault::from)
        .context("apply database migrations")?;
    let closed = connection.close().await.map_err(DbFault::from);
    closed.context("close the connection")
}

fn server(config: &DatabaseConfig) -> PgConnectOptions {
    config
        .server
        .clone()
        .application_name("exampleworker")
        // `PgBouncer` rejects this parameter, and `PostgreSQL` 12 made it needless.
        .extra_float_digits(None)
}

fn milliseconds(duration: Duration) -> String {
    format!("{}ms", duration.as_millis())
}
