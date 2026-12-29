//! `PostgreSQL` and NATS adapters around [`exampleworker_core`].

pub mod config;
pub mod db;
mod maintenance;
pub mod messaging;
mod metrics;
pub mod nats;
mod probes;
mod shutdown;
mod telemetry;

use std::{num::NonZeroU32, sync::Arc};

use anyhow::{Context, bail};
use tokio::{net::TcpListener, task::JoinSet};
use tracing::info;

pub use crate::metrics::Metrics;
use crate::{
    config::{Cli, Command, Config, from_process},
    db::PgStore,
    messaging::{Broker, Consumer, Health, Relay},
    nats::Nats,
};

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
    let telemetry = telemetry::init(&config.telemetry)?;
    let result = match command {
        Command::Migrate => migrate(config).await,
        Command::Redrive { limit } => redrive(config, limit).await,
        Command::Serve | Command::CheckConfig => serve(config).await,
    };
    telemetry.shutdown().await;
    result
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

async fn serve(config: Config) -> anyhow::Result<()> {
    let pool = db::connect(&config.database).await?;
    let broker = Arc::new(Nats::connect(config.nats.clone()).await?);
    let probes = TcpListener::bind(config.probe_addr)
        .await
        .with_context(|| format!("bind HTTP_HOST and HTTP_PORT {}", config.probe_addr))?;
    info!(probes = %probes.local_addr()?, version = VERSION, "started");

    let stop = shutdown::on_signal();
    let mut tasks = spawn(&config, PgStore::new(pool.clone()), &broker, probes, &stop);
    // A task that ends early also stops the process.
    let ended = stop.run_until_cancelled(tasks.join_next()).await.flatten();
    stop.cancel();

    info!(grace = ?config.shutdown_grace, "draining");
    tokio::time::timeout(config.shutdown_grace, finish(tasks))
        .await
        .context("shutdown grace period ended with work in flight")??;
    pool.close().await;
    match ended {
        None => Ok(()),
        Some(Ok(Ok(()))) => bail!("a task ended before the process was told to stop"),
        Some(failed) => failed.context("a task panicked")?,
    }
}

fn spawn(
    config: &Config,
    store: PgStore,
    broker: &Arc<Nats>,
    probes: TcpListener,
    stop: &tokio_util::sync::CancellationToken,
) -> JoinSet<anyhow::Result<()>> {
    let (metrics, health) = (Metrics::default(), Health::default());
    let consumer = Consumer {
        broker: Arc::clone(broker),
        store: Arc::new(store.clone()),
        metrics: metrics.clone(),
        health: health.clone(),
    };
    let relay = Relay {
        outbox: store.clone(),
        broker: Arc::clone(broker),
        metrics: metrics.clone(),
        interval: config.outbox_interval,
        batch: config.outbox_batch,
    };
    let backlog = maintenance::observe_backlog(
        Arc::clone(broker),
        store.clone(),
        metrics.clone(),
        stop.clone(),
    );
    let purge = maintenance::purge_inbox(store, stop.clone());
    let connection = Arc::clone(broker);
    let is_ready = move || health.is_ready() && connection.is_connected();
    let (consumer_stop, relay_stop) = (stop.clone(), stop.clone());

    let mut tasks = JoinSet::new();
    tasks.spawn(probes::serve(probes, metrics, is_ready, stop.clone()));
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

async fn finish(mut tasks: JoinSet<anyhow::Result<()>>) -> anyhow::Result<()> {
    while let Some(ended) = tasks.join_next().await {
        ended.context("a task panicked")??;
    }
    Ok(())
}
