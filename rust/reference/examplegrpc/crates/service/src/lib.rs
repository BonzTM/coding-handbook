//! gRPC adapter around [`examplegrpc_core`].

pub mod config;
pub mod environment;
pub mod grpc;
mod metrics;
mod probes;
mod shutdown;
mod telemetry;

use std::sync::Arc;

use anyhow::Context;
use examplegrpc_core::{Clock, MemoryStore, WidgetService};
use jiff::Timestamp;
use tokio::{net::TcpListener, task::JoinSet};
use tracing::info;

use crate::config::{Cli, Config};
pub use crate::metrics::Metrics;

/// Version from the manifest and the commit the binary was built from.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("BUILD_COMMIT"), ")");

/// Serves until the process is told to stop.
///
/// # Errors
///
/// Fails when configuration is invalid, a listener cannot start, or in-flight
/// calls do not finish within the shutdown grace period.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    let config = Config::try_from(cli)?;
    let telemetry = telemetry::init(&config.telemetry)?;
    let result = serve(&config).await;
    telemetry.shutdown().await;
    result
}

async fn serve(config: &Config) -> anyhow::Result<()> {
    let metrics = Metrics::default();
    let widgets = WidgetService::new(MemoryStore::default(), Arc::new(SystemClock));
    let server = grpc::Server::new(&config.grpc, widgets, metrics.clone()).await?;
    let calls = bind("GRPC_ADDR", config.grpc.addr).await?;
    let probes = bind("PROBE_ADDR", config.probe_addr).await?;
    info!(grpc = %calls.local_addr()?, probes = %probes.local_addr()?, version = VERSION, "listening");

    let stop = shutdown::on_signal();
    let mut tasks = JoinSet::new();
    tasks.spawn(probes::serve(probes, metrics, stop.clone()));
    tasks.spawn(server.serve(calls, stop.clone()));
    // A listener that fails also stops the process.
    let ended = stop.run_until_cancelled(tasks.join_next()).await.flatten();
    stop.cancel();

    info!(grace = ?config.shutdown_grace, "draining");
    let drained = tokio::time::timeout(config.shutdown_grace, finish(tasks)).await;
    if let Some(ended) = ended {
        ended??;
    }
    drained.context("shutdown grace period ended with calls in flight")?
}

async fn finish(mut tasks: JoinSet<anyhow::Result<()>>) -> anyhow::Result<()> {
    while let Some(ended) = tasks.join_next().await {
        ended??;
    }
    Ok(())
}

async fn bind(key: &str, addr: std::net::SocketAddr) -> anyhow::Result<TcpListener> {
    TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind {key} {addr}"))
}

#[derive(Debug)]
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}
