//! HTTP and `PostgreSQL` adapters around [`exampleservice_core`].

pub mod auth;
pub mod config;
pub mod db;
pub mod environment;
pub mod http;
mod maintenance;
pub mod metrics;
mod shutdown;
mod telemetry;

use std::sync::Arc;

use anyhow::Context;
use exampleservice_core::{Clock, MemoryStore, WidgetService, WidgetStore};
use jiff::Timestamp;
use tokio::net::TcpListener;
use tokio_util::task::TaskTracker;
use tracing::info;

use crate::{
    auth::Authenticator,
    config::{Cli, Command, Config, MigrationConfig, StorageConfig},
    db::PgStore,
    http::AppState,
    metrics::Metrics,
};

/// Version from the manifest and the commit the binary was built from.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("BUILD_COMMIT"), ")");

/// Runs the requested command until it finishes or the process is told to stop.
///
/// # Errors
///
/// Fails when configuration is invalid, a dependency is unavailable at
/// startup, or the server cannot drain within the shutdown grace period.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    match cli.command.unwrap_or(Command::Serve) {
        Command::CheckConfig => Config::try_from(cli.args).map(|_| ()),
        Command::Migrate => migrate(cli.args.try_into()?).await,
        Command::Serve => serve(cli.args.try_into()?).await,
    }
}

async fn migrate(config: MigrationConfig) -> anyhow::Result<()> {
    let telemetry = telemetry::init(&config.telemetry)?;
    let result = db::migrate(&config.database).await;
    telemetry.shutdown().await;
    result
}

async fn serve(config: Config) -> anyhow::Result<()> {
    let telemetry = telemetry::init(&config.telemetry)?;
    let result = match &config.storage {
        StorageConfig::Memory => {
            tracing::warn!("STORAGE=memory loses all data on exit");
            serve_with(&config, MemoryStore::default(), Metrics::new(None)).await
        }
        StorageConfig::Postgres(database) => {
            if database.migrate_on_startup {
                db::migrate(database).await?;
            }
            let pool = db::connect(database).await?;
            let metrics = Metrics::new(Some(pool.clone()));
            let result = serve_with(&config, PgStore::new(pool.clone()), metrics).await;
            // After a failed drain, requests still hold connections, and
            // closing the pool would wait for them past the grace period.
            if result.is_ok() {
                pool.close().await;
            }
            result
        }
    };
    telemetry.shutdown().await;
    result
}

async fn serve_with<S: WidgetStore>(
    config: &Config,
    store: S,
    metrics: Metrics,
) -> anyhow::Result<()> {
    let (authenticator, refresher) = Authenticator::new(&config.auth)?;
    let widgets = Arc::new(WidgetService::new(
        store,
        Arc::new(SystemClock),
        config.idempotency_ttl,
    ));
    let listener = TcpListener::bind(config.http.addr)
        .await
        .with_context(|| format!("bind HTTP_ADDR {}", config.http.addr))?;
    info!(addr = %listener.local_addr()?, version = VERSION, "listening");

    let stop = shutdown::on_signal();
    let tasks = TaskTracker::new();
    tasks.spawn(maintenance::purge_expired_keys(
        Arc::clone(&widgets),
        stop.clone(),
    ));
    if let Some(refresher) = refresher {
        tasks.spawn(refresher.run(stop.clone()));
    }
    tasks.close();

    let app = http::router(
        AppState {
            widgets,
            authenticator: Arc::new(authenticator),
            metrics,
            stopping: stop.clone(),
        },
        &config.http,
    );
    let connections = http::accept(listener, app, &config.http, &stop).await;

    info!(grace = ?config.shutdown_grace, "draining");
    tokio::time::timeout(config.shutdown_grace, async {
        connections.shutdown().await;
        tasks.wait().await;
    })
    .await
    .context("shutdown grace period ended with work in flight")
}

#[derive(Debug)]
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}
