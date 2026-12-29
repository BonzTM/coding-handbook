//! gRPC adapter around [`examplegrpc_core`].

pub mod auth;
pub mod config;
pub mod grpc;
mod healthcheck;
mod metrics;
mod probes;
mod shutdown;
mod source;
mod tasks;
mod telemetry;

use std::sync::Arc;

use anyhow::Context;
use examplegrpc_core::{Clock, MemoryStore, WidgetService};
use jiff::Timestamp;
use tokio::net::TcpListener;
use tokio_util::task::AbortOnDropHandle;
use tracing::info;

pub use crate::metrics::Metrics;
use crate::{
    auth::Authenticator,
    config::{Cli, Command, Config},
    shutdown::Shutdown,
    tasks::Tasks,
    telemetry::Telemetry,
};

/// Version from the manifest and the commit the binary was built from.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (", env!("BUILD_COMMIT"), ")");

/// Runs the requested command. Serving ends when the process is told to stop.
///
/// # Errors
///
/// Fails when configuration is invalid, a listener cannot start, or in-flight
/// calls do not finish within the shutdown grace period.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    let command = cli.command.unwrap_or(Command::Serve);
    if command == Command::Healthcheck {
        return healthcheck::check(cli.http_port());
    }
    let config = Config::try_from(cli)?;
    if command == Command::CheckConfig {
        return Ok(());
    }
    let shutdown = Shutdown::on_signal(config.shutdown.drain_delay)?;
    let telemetry = telemetry::init(&config.telemetry, &config.environment)?;
    let result = serve(&config, &telemetry, &shutdown).await;
    telemetry.shutdown().await;
    result
}

async fn serve(config: &Config, telemetry: &Telemetry, shutdown: &Shutdown) -> anyhow::Result<()> {
    let metrics = Metrics::new(&telemetry.meter());
    let widgets = WidgetService::new(MemoryStore::default(), Arc::new(SystemClock));
    let (authenticator, refresher) = Authenticator::new(&config.auth)?;
    let authenticator = Arc::new(authenticator);
    let caller = Arc::clone(&authenticator);
    let server = grpc::Server::new(&config.grpc, widgets, caller, metrics).await?;
    let calls = bind("GRPC_PORT", config.grpc.addr).await?;
    let probes = bind("HTTP_PORT", config.probe_addr).await?;
    info!(grpc = %calls.local_addr()?, probes = %probes.local_addr()?, "listening");

    let draining = shutdown.draining.clone();
    let is_ready = move || {
        let ready = !draining.is_cancelled() && authenticator.is_ready();
        std::future::ready(ready)
    };
    let _probes = AbortOnDropHandle::new(tokio::spawn(probes::serve(probes, is_ready)));

    let mut tasks = Tasks::default();
    if let Some(refresher) = refresher {
        let stop = shutdown.stop.clone();
        tasks.spawn(async move {
            refresher.run(stop).await;
            Ok(())
        });
    }
    let (draining, stop) = (shutdown.draining.clone(), shutdown.stop.clone());
    tasks.spawn(server.serve(calls, draining, stop));
    tasks.run(shutdown, config.shutdown.grace).await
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
