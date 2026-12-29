//! Connection handling with limits that `axum::serve` does not offer.

use std::{sync::Arc, time::Duration};

use axum::Router;
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::{
        conn::auto::Builder,
        graceful::{GracefulShutdown, Watcher},
    },
    service::TowerToHyperService,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Semaphore,
};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};

use crate::config::HttpConfig;

// Accept fails when the process runs out of file descriptors. Wait for
// connections to close instead of spinning.
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);
const HTTP2_KEEP_ALIVE: Duration = Duration::from_secs(20);

/// Accepts connections until `stop` is cancelled.
///
/// Returns the open connections. Await `shutdown` on them to let in-flight
/// requests finish.
///
/// `axum::serve` gives hyper no timer, so hyper's header timeout never fires
/// and a client can hold a connection open by sending its request head slowly.
/// This loop sets the timer and caps the number of connections.
///
/// A client that stops reading its response still holds a connection. A
/// reverse proxy in front of the service absorbs such clients.
pub async fn accept(
    listener: TcpListener,
    app: Router,
    config: &HttpConfig,
    stop: &CancellationToken,
) -> GracefulShutdown {
    let builder = Arc::new(connection_builder(config.header_timeout));
    let slots = Arc::new(Semaphore::new(config.max_connections.get()));
    let connections = GracefulShutdown::new();
    while let Some(next) = stop
        .run_until_cancelled(accept_one(&listener, &slots))
        .await
    {
        let Some((stream, slot)) = next else { continue };
        let connection = serve(
            Arc::clone(&builder),
            stream,
            app.clone(),
            connections.watcher(),
        );
        tokio::spawn(async move {
            connection.await;
            drop(slot);
        });
    }
    connections
}

fn connection_builder(header_timeout: Duration) -> Builder<TokioExecutor> {
    let mut builder = Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(header_timeout);
    builder
        .http2()
        .timer(TokioTimer::new())
        .keep_alive_interval(HTTP2_KEEP_ALIVE);
    builder
}

/// Waits for a free slot before it accepts, so excess clients queue in the
/// kernel backlog.
async fn accept_one(
    listener: &TcpListener,
    slots: &Arc<Semaphore>,
) -> Option<(TcpStream, tokio::sync::OwnedSemaphorePermit)> {
    let slot = Arc::clone(slots).acquire_owned().await.ok()?;
    match listener.accept().await {
        Ok((stream, _)) => {
            // Small HTTP/2 frames must not wait for earlier acknowledgements.
            if let Err(error) = stream.set_nodelay(true) {
                debug!(%error, "cannot set TCP_NODELAY");
            }
            Some((stream, slot))
        }
        Err(error) => {
            error!(%error, "accept failed");
            tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
            None
        }
    }
}

async fn serve(
    builder: Arc<Builder<TokioExecutor>>,
    stream: TcpStream,
    app: Router,
    watcher: Watcher,
) {
    let connection = builder.serve_connection(TokioIo::new(stream), TowerToHyperService::new(app));
    if let Err(error) = watcher.watch(connection).await {
        // Clients disconnect at any time, so this is not a service fault.
        debug!(error, "connection ended early");
    }
}
