//! `PostgreSQL` and NATS adapters around [`exampleworker_core`].

pub mod config;
pub mod db;
mod maintenance;
pub mod messaging;
mod metrics;
pub mod nats;
mod probes;
mod shutdown;
mod tasks;
mod telemetry;

use std::{num::NonZeroU32, sync::Arc, time::Duration};

use anyhow::Context;
use sqlx::PgPool;
use tokio::{net::TcpListener, time::timeout};
use tokio_util::task::AbortOnDropHandle;
use tracing::{info, warn};

pub use crate::metrics::Metrics;
use crate::{
    config::{Cli, Command, Config, from_process},
    db::PgStore,
    messaging::{Broker, Consumer, Health, Relay},
    nats::Nats,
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
/// startup, a task ends early, or running work does not finish within the
/// shutdown grace period.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    let config = Config::load(cli.args, &from_process)?;
    let command = cli.command.unwrap_or(Command::Serve);
    if command == Command::CheckConfig {
        return Ok(());
    }
    let shutdown = Shutdown::on_signal(config.shutdown.drain_delay)?;
    let telemetry = telemetry::init(&config.telemetry, &config.environment)?;
    // The future of a whole command is too large for the stack.
    let result = match command {
        Command::Migrate => until_stopped(&shutdown, Box::pin(migrate(config))).await,
        Command::Redrive { limit } => {
            until_stopped(&shutdown, Box::pin(redrive(config, limit))).await
        }
        Command::Serve | Command::CheckConfig => serve(config, &telemetry, &shutdown).await,
    };
    telemetry.shutdown().await;
    result
}

/// Ends a command at the first stop signal. Both commands work in transactions,
/// so nothing stays half done.
async fn until_stopped(
    shutdown: &Shutdown,
    command: impl Future<Output = anyhow::Result<()>>,
) -> anyhow::Result<()> {
    let ended = shutdown.draining.run_until_cancelled(command).await;
    ended.context("stopped before the command was complete")?
}

async fn migrate(config: Config) -> anyhow::Result<()> {
    db::migrate(&config.database).await?;
    Nats::connect(config.nats).await?.provision().await
}

async fn redrive(config: Config, limit: NonZeroU32) -> anyhow::Result<()> {
    let store = PgStore::new(db::connect(&config.database).await?);
    let broker = Nats::connect(config.nats).await?;
    let published = store.redrive(limit, &broker).await?;
    info!(published, "dead letters published again");
    Ok(())
}

async fn serve(config: Config, telemetry: &Telemetry, shutdown: &Shutdown) -> anyhow::Result<()> {
    let connected = db::connect(&config.database);
    let Some(pool) = shutdown.draining.run_until_cancelled(connected).await else {
        return Ok(());
    };
    let pool = pool?;
    let result = process(&config, &pool, telemetry, shutdown).await;
    if timeout(CLOSE_LIMIT, pool.close()).await.is_err() {
        warn!("the pool did not close in time");
    }
    result
}

async fn process(
    config: &Config,
    pool: &PgPool,
    telemetry: &Telemetry,
    shutdown: &Shutdown,
) -> anyhow::Result<()> {
    let broker = Arc::new(Nats::connect(config.nats.clone()).await?);
    let listener = TcpListener::bind(config.probe_addr)
        .await
        .with_context(|| format!("bind HTTP_HOST and HTTP_PORT {}", config.probe_addr))?;
    info!(probes = %listener.local_addr()?, "started");

    let (meter, health) = (telemetry.meter(), Health::default());
    db::observe_pool(&meter, pool.clone());
    let (ready, connection) = (health.clone(), Arc::clone(&broker));
    let draining = shutdown.draining.clone();
    let is_ready =
        move || !draining.is_cancelled() && ready.is_ready() && connection.is_connected();
    let _probes = AbortOnDropHandle::new(tokio::spawn(probes::serve(listener, is_ready)));

    let store = PgStore::new(pool.clone());
    let tasks = start(
        config,
        &store,
        &broker,
        &Metrics::new(&meter),
        health,
        shutdown,
    );
    tasks.run(shutdown, config.shutdown.grace).await
}

fn start(
    config: &Config,
    store: &PgStore,
    broker: &Arc<Nats>,
    metrics: &Metrics,
    health: Health,
    shutdown: &Shutdown,
) -> Tasks {
    let consumer = Consumer {
        broker: Arc::clone(broker),
        store: Arc::new(store.clone()),
        metrics: metrics.clone(),
        health,
    };
    let relay = Relay {
        outbox: store.clone(),
        broker: Arc::clone(broker),
        metrics: metrics.clone(),
        interval: config.outbox_interval,
        batch: config.outbox_batch,
    };
    let stop = || shutdown.stop.clone();
    let (waiting, parked) = (Arc::clone(broker), store.clone());
    let backlog = maintenance::observe_backlog(waiting, parked, metrics.clone(), stop());
    let purge = maintenance::purge_inbox(store.clone(), stop());
    let (consumer_stop, relay_stop) = (stop(), stop());

    let mut tasks = Tasks::default();
    tasks.spawn(succeed(async move { consumer.run(consumer_stop).await }));
    tasks.spawn(succeed(async move { relay.run(relay_stop).await }));
    tasks.spawn(succeed(backlog));
    tasks.spawn(succeed(purge));
    tasks
}

/// Gives a loop that cannot fail the result type of its set.
async fn succeed(work: impl Future<Output = ()>) -> anyhow::Result<()> {
    work.await;
    Ok(())
}
