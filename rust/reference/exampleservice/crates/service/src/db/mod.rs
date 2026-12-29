//! `PostgreSQL` pool, migrations, and the widget store.

mod widgets;

use std::time::Duration;

use anyhow::Context;
use sqlx::{
    Connection, PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use tracing::warn;
pub use widgets::PgStore;

use crate::config::DatabaseConfig;

/// Opens the pool and checks that the server answers.
///
/// # Errors
///
/// Fails when the server cannot be reached.
pub async fn connect(config: &DatabaseConfig) -> anyhow::Result<PgPool> {
    let limits = &config.limits;
    let options = server(config).options([
        ("statement_timeout", milliseconds(limits.statement_timeout)),
        ("lock_timeout", milliseconds(limits.lock_timeout)),
    ]);
    PgPoolOptions::new()
        .max_connections(limits.max_connections.get())
        .acquire_timeout(limits.acquire_timeout)
        .max_lifetime(limits.max_lifetime)
        .connect_with(options)
        .await
        .context("connect to PostgreSQL")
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
        .context("connect to PostgreSQL")?;
    sqlx::migrate!()
        .run(&mut connection)
        .await
        .context("apply database migrations")?;
    connection.close().await.context("close the connection")
}

fn server(config: &DatabaseConfig) -> PgConnectOptions {
    if !matches!(
        config.server.get_ssl_mode(),
        PgSslMode::VerifyCa | PgSslMode::VerifyFull
    ) {
        warn!("DATABASE_URL does not verify the server; use sslmode=verify-full in production");
    }
    config.server.clone().application_name("exampleservice")
}

fn milliseconds(duration: Duration) -> String {
    format!("{}ms", duration.as_millis())
}
