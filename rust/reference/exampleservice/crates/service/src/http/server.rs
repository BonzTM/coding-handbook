//! Connection handling with limits that `axum::serve` does not offer.

use std::{error::Error, net::SocketAddr, sync::Arc, time::Duration};

use axum::{Extension, Router};
use hyper::server::conn::http1;
use hyper_util::{
    rt::TokioIo,
    server::graceful::{GracefulShutdown, Watcher},
    service::TowerToHyperService,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{OwnedSemaphorePermit, Semaphore},
};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};

use super::{head_timer::HeadTimer, observe::Peer};
use crate::config::HttpConfig;

// Accept fails when the process runs out of file descriptors. Wait for
// connections to close instead of spinning.
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

/// Accepts HTTP/1.1 connections until `stop` is cancelled.
///
/// Returns the open connections. Await `shutdown` on them to let in-flight
/// requests finish.
///
/// `axum::serve` gives hyper no timer, so hyper's header timeout never fires
/// and a client can hold a connection open by sending its request head slowly.
/// This loop sets the timer and caps the number of connections. It does not
/// speak HTTP/2, because an HTTP/2 client that answers pings can keep an idle
/// connection, and with it a slot, for ever. The proxy in front speaks HTTP/2
/// to clients.
///
/// A client that stops reading its response still holds a connection. A
/// reverse proxy in front of the service absorbs such clients.
pub async fn accept(
    listener: TcpListener,
    app: Router,
    config: &HttpConfig,
    stop: &CancellationToken,
) -> GracefulShutdown {
    let slots = Arc::new(Semaphore::new(config.max_connections.get()));
    let connections = GracefulShutdown::new();
    while let Some(next) = stop
        .run_until_cancelled(accept_one(&listener, &slots))
        .await
    {
        let Some((stream, peer, slot)) = next else {
            continue;
        };
        let app = app.clone().layer(Extension(Peer(peer.ip())));
        let connection = serve(stream, app, config.clone(), connections.watcher());
        tokio::spawn(async move {
            connection.await;
            drop(slot);
        });
    }
    connections
}

/// Waits for a free slot before it accepts, so excess clients queue in the
/// kernel backlog.
async fn accept_one(
    listener: &TcpListener,
    slots: &Arc<Semaphore>,
) -> Option<(TcpStream, SocketAddr, OwnedSemaphorePermit)> {
    let slot = Arc::clone(slots).acquire_owned().await.ok()?;
    match listener.accept().await {
        Ok((stream, peer)) => {
            // A small response must not wait for an earlier acknowledgement.
            if let Err(error) = stream.set_nodelay(true) {
                debug!(%error, "cannot set TCP_NODELAY");
            }
            Some((stream, peer, slot))
        }
        Err(error) => {
            error!(
                error_type = "network",
                error = &error as &dyn Error,
                "accept failed"
            );
            tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
            None
        }
    }
}

async fn serve(stream: TcpStream, app: Router, config: HttpConfig, watcher: Watcher) {
    let timer = HeadTimer::new(config.header_timeout);
    let io = TokioIo::new(timer.watch(stream));
    let connection = http1::Builder::new()
        .timer(timer)
        .header_read_timeout(config.idle_timeout)
        .serve_connection(io, TowerToHyperService::new(app));
    if let Err(error) = watcher.watch(connection).await {
        // Clients disconnect at any time, so this is not a service fault.
        debug!(%error, "connection ended early");
    }
}
