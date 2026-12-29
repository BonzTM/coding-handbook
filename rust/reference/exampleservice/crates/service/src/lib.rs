//! HTTP and `PostgreSQL` adapters around [`exampleservice_core`].

pub mod auth;
pub mod cached_check;
pub mod config;
pub mod db;
mod healthcheck;
pub mod http;
mod maintenance;
pub mod metrics;
mod shutdown;
mod source;
mod tasks;
mod telemetry;

use std::{sync::Arc, time::Duration};

use anyhow::Context;
use exampleservice_core::{Ambient, MemoryStore, WidgetId, WidgetService, WidgetStore};
use jiff::Timestamp;
use opentelemetry::metrics::Meter;
use tokio::{net::TcpListener, time::timeout};
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    auth::Authenticator,
    cached_check::CachedCheck,
    config::{Cli, Command, Config, MigrationConfig, StorageConfig, from_process},
    db::PgStore,
    http::AppState,
    metrics::Metrics,
    shutdown::Shutdown,
    tasks::Tasks,
    telemetry::Telemetry,
};

/// Time to close the pool. The flush of the telemetry has its own limit, and
/// both fit into the 5 s that the platform plans for them.
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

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
        Command::CheckConfig => Config::load(cli.args, &from_process).map(|_| ()),
        Command::Healthcheck => healthcheck::check(cli.args.http_port()),
        Command::Migrate => migrate(MigrationConfig::load(cli.args, &from_process)?).await,
        Command::Serve => serve(Config::load(cli.args, &from_process)?).await,
    }
}

async fn migrate(config: MigrationConfig) -> anyhow::Result<()> {
    // A migration that has started must finish. PostgreSQL can complete a
    // concurrent index build that SQLx then does not know. The first signal is
    // therefore only logged, and a second one ends the process.
    let _shutdown = Shutdown::on_signal(config.shutdown.drain_delay)?;
    let telemetry = telemetry::init(&config.telemetry, &config.environment)?;
    let migrated = db::migrate(&config.database).await;
    telemetry.shutdown().await;
    migrated
}

async fn serve(config: Config) -> anyhow::Result<()> {
    let shutdown = Shutdown::on_signal(config.shutdown.drain_delay)?;
    let telemetry = telemetry::init(&config.telemetry, &config.environment)?;
    let result = serve_storage(&config, &telemetry, &shutdown).await;
    telemetry.shutdown().await;
    result
}

async fn serve_storage(
    config: &Config,
    telemetry: &Telemetry,
    shutdown: &Shutdown,
) -> anyhow::Result<()> {
    let meter = telemetry.meter();
    let database = match &config.storage {
        StorageConfig::Memory => {
            warn!("STORAGE=memory loses all data on exit");
            return serve_with(config, MemoryStore::default(), &meter, shutdown).await;
        }
        StorageConfig::Postgres(database) => database,
    };
    let connected = db::connect(database);
    let Some(pool) = shutdown.draining.run_until_cancelled(connected).await else {
        return Ok(());
    };
    let pool = pool?;
    db::observe_pool(&meter, pool.clone());
    let result = serve_with(config, PgStore::new(pool.clone()), &meter, shutdown).await;
    // Requests that did not finish still hold connections.
    if timeout(CLOSE_LIMIT, pool.close()).await.is_err() {
        warn!("the pool did not close in time");
    }
    result
}

async fn serve_with<S: WidgetStore>(
    config: &Config,
    store: S,
    meter: &Meter,
    shutdown: &Shutdown,
) -> anyhow::Result<()> {
    let (authenticator, refresher) = Authenticator::new(&config.auth)?;
    let widgets = Arc::new(WidgetService::new(store, Arc::new(System)));
    let metrics = Metrics::new(meter);
    let addr = config.http.addr();
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind HTTP_HOST and HTTP_PORT {addr}"))?;
    info!(addr = %listener.local_addr()?, "listening");

    let mut tasks = Tasks::default();
    let (purged, counted, stop) = (Arc::clone(&widgets), metrics.clone(), shutdown.stop.clone());
    tasks.spawn(async move {
        maintenance::purge_expired_keys(purged, counted, stop).await;
        Ok(())
    });
    if let Some(refresher) = refresher {
        let stop = shutdown.stop.clone();
        tasks.spawn(async move {
            refresher.run(stop).await;
            Ok(())
        });
    }
    let state = AppState {
        widgets,
        authenticator: Arc::new(authenticator),
        metrics,
        storage: Arc::new(CachedCheck::default()),
        draining: shutdown.draining.clone(),
    };
    let app = http::router(state, &config.http);
    let (http, stop) = (config.http.clone(), shutdown.stop.clone());
    tasks.spawn(async move {
        let connections = http::accept(listener, app, &http, &stop).await;
        connections.shutdown().await;
        Ok(())
    });
    tasks.run(shutdown, config.shutdown.grace).await
}

/// The system clock and a random source.
#[derive(Debug)]
struct System;

impl Ambient for System {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }

    fn new_widget_id(&self) -> WidgetId {
        WidgetId::new(Uuid::now_v7())
    }
}
