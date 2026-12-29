//! HTTP and `PostgreSQL` adapters around [`exampleservice_core`].

pub mod auth;
pub mod config;
pub mod db;
pub mod http;
mod maintenance;
pub mod metrics;
mod shutdown;
mod telemetry;

use std::{sync::Arc, time::Duration};

use anyhow::{Context, ensure};
use exampleservice_core::{Ambient, MemoryStore, WidgetId, WidgetService, WidgetStore};
use hyper_util::server::graceful::GracefulShutdown;
use jiff::Timestamp;
use opentelemetry::metrics::Meter;
use tokio::{
    net::TcpListener,
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    auth::Authenticator,
    config::{Cli, Command, Config, MigrationConfig, StorageConfig, from_process},
    db::PgStore,
    http::{AppState, StorageCheck},
    metrics::Metrics,
    shutdown::Shutdown,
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
        Command::Migrate => migrate(MigrationConfig::load(cli.args, &from_process)?).await,
        Command::Serve => serve(Config::load(cli.args, &from_process)?).await,
    }
}

async fn migrate(config: MigrationConfig) -> anyhow::Result<()> {
    let shutdown = Shutdown::on_signal(config.shutdown.drain_delay)?;
    let telemetry = telemetry::init(&config.telemetry, &config.environment)?;
    let migrated = db::migrate(&config.database);
    // Each migration runs in a transaction, so a stop leaves no half of one.
    let migrated = shutdown.draining.run_until_cancelled(migrated).await;
    telemetry.shutdown().await;
    migrated.context("stopped before the migrations were complete")?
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
    metrics::observe_pool(&meter, pool.clone());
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

    let mut tasks = JoinSet::new();
    let (purged, stop) = (Arc::clone(&widgets), shutdown.stop.clone());
    tasks.spawn(maintenance::purge_expired_keys(
        purged,
        metrics.clone(),
        stop,
    ));
    if let Some(refresher) = refresher {
        tasks.spawn(refresher.run(shutdown.stop.clone()));
    }
    let app = http::router(
        AppState {
            widgets,
            authenticator: Arc::new(authenticator),
            metrics,
            storage: Arc::new(StorageCheck::default()),
            draining: shutdown.draining.clone(),
        },
        &config.http,
    );
    let accepting = http::accept(listener, app, &config.http, &shutdown.stop);
    let (connections, tasks_ended) = tokio::join!(accepting, supervise(&mut tasks, shutdown));
    let drained = drain(config.shutdown.grace, connections, tasks).await;
    tasks_ended.and(drained)
}

/// Waits for the first task to end. A task that ends before the stop has failed,
/// and the process must not continue without it.
async fn supervise(tasks: &mut JoinSet<()>, shutdown: &Shutdown) -> anyhow::Result<()> {
    let ended = tasks.join_next().await.transpose();
    let early = !shutdown.stop.is_cancelled();
    shutdown.now();
    ended.context("a background task panicked")?;
    ensure!(!early, "a background task ended early");
    Ok(())
}

/// Lets accepted work finish. What remains at the end is cancelled when the
/// runtime stops.
async fn drain(
    grace: Duration,
    connections: GracefulShutdown,
    tasks: JoinSet<()>,
) -> anyhow::Result<()> {
    info!(?grace, "draining");
    let end = Instant::now() + grace;
    let finished = timeout_at(end, connections.shutdown()).await;
    let ended = timeout_at(end, tasks.join_all()).await;
    let finished = finished.is_ok() && ended.is_ok();
    ensure!(finished, "shutdown grace period ended with work in flight");
    Ok(())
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
