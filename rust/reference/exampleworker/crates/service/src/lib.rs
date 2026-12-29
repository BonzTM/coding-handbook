//! Broker, storage, and process wiring around [`exampleworker_core`].

pub mod config;
pub mod messaging;
mod metrics;
mod probes;
mod shutdown;
mod telemetry;

use std::sync::Arc;

use anyhow::Context;
use exampleworker_core::{Backoff, Clock};
use jiff::Timestamp;
use tokio::{net::TcpListener, task::JoinSet};
use tracing::info;

pub use crate::metrics::Metrics;
use crate::{
    config::Config,
    messaging::{
        Consumer, MemoryBroker, MemoryDeadLetters, MemoryOutbox, MemoryProjection, OutboxRecord,
        Relay,
    },
};

/// Version from the manifest and the commit the binary was built from.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("BUILD_COMMIT"), ")");

/// Consumes events and relays the outbox until the process is told to stop.
///
/// # Errors
///
/// Fails when a task ends unexpectedly or running work does not finish within
/// the shutdown grace period.
pub async fn run(config: Config) -> anyhow::Result<()> {
    let telemetry = telemetry::init(&config.telemetry)?;
    let result = work(&config).await;
    telemetry.shutdown().await;
    result
}

async fn work(config: &Config) -> anyhow::Result<()> {
    let metrics = Metrics::default();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    // Replace these with adapters for your broker and database.
    let broker = MemoryBroker::default();
    let outbox = MemoryOutbox::new([demo_record()]);
    let consumer = Consumer {
        broker: broker.clone(),
        projection: MemoryProjection::default(),
        dead_letters: MemoryDeadLetters::default(),
        clock: Arc::clone(&clock),
        metrics: metrics.clone(),
        backoff: Backoff::new(config.base_backoff, config.max_backoff),
    };
    let relay = Relay {
        outbox,
        broker,
        clock,
        metrics: metrics.clone(),
        interval: config.outbox_interval,
        batch: config.outbox_batch,
    };
    let probes = TcpListener::bind(config.probe_addr)
        .await
        .with_context(|| format!("bind PROBE_ADDR {}", config.probe_addr))?;
    info!(probes = %probes.local_addr()?, version = VERSION, "started");

    let stop = shutdown::on_signal();
    let mut tasks = JoinSet::new();
    tasks.spawn(probes::serve(probes, metrics, stop.clone()));
    let (consumer_stop, relay_stop) = (stop.clone(), stop.clone());
    tasks.spawn(async move { consumer.run(consumer_stop).await });
    tasks.spawn(async move { relay.run(relay_stop).await });
    // A task that ends early also stops the process.
    let ended = stop.run_until_cancelled(tasks.join_next()).await.flatten();
    stop.cancel();

    info!(grace = ?config.shutdown_grace, "draining");
    let drained = tokio::time::timeout(config.shutdown_grace, finish(tasks)).await;
    if let Some(ended) = ended {
        ended??;
    }
    drained.context("shutdown grace period ended with work in flight")?
}

async fn finish(mut tasks: JoinSet<anyhow::Result<()>>) -> anyhow::Result<()> {
    while let Some(ended) = tasks.join_next().await {
        ended??;
    }
    Ok(())
}

/// Sends one event through the whole path, because this example has no
/// upstream service to do it.
fn demo_record() -> OutboxRecord {
    OutboxRecord::new(
        "demo-1",
        r#"{"id":"demo-1","type":"widget.created","tenant_id":"demo","widget_id":"w1","name":"Demo"}"#,
    )
}

#[derive(Debug)]
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}
