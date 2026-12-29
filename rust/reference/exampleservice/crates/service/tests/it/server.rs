//! Connection limits and draining over real sockets.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{Router, routing::get};
use exampleservice::http::accept;
use hyper_util::server::graceful::GracefulShutdown;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Notify,
    task::JoinHandle,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use crate::support::config;

const PATIENCE: Duration = Duration::from_secs(10);
const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nhost: test\r\nconnection: close\r\n\r\n";

struct Server {
    addr: SocketAddr,
    stop: CancellationToken,
    accepting: JoinHandle<GracefulShutdown>,
}

async fn start(app: Router, flags: &[&str]) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = CancellationToken::new();
    let (config, token) = (config(flags), stop.clone());
    let accepting = tokio::spawn(async move { accept(listener, app, &config.http, &token).await });
    Server {
        addr,
        stop,
        accepting,
    }
}

async fn read_all(stream: &mut TcpStream) -> String {
    let mut text = String::new();
    timeout(PATIENCE, stream.read_to_string(&mut text))
        .await
        .unwrap()
        .unwrap();
    text
}

#[tokio::test]
async fn slow_request_heads_are_disconnected() {
    let server = start(ok(), &["--http-header-timeout=100ms"]).await;

    let mut slow = TcpStream::connect(server.addr).await.unwrap();
    slow.write_all(b"GET / HTTP/1.1\r\nhost:").await.unwrap();
    // The server closes the connection. No response body arrives.
    assert!(!read_all(&mut slow).await.contains("200 OK"));
}

fn ok() -> Router {
    Router::new().route("/", get(async || "ok"))
}

/// Sends a request that keeps the connection open, and reads the response.
async fn request(stream: &mut TcpStream) {
    let head = b"GET / HTTP/1.1\r\nhost: test\r\n\r\n";
    stream.write_all(head).await.unwrap();
    let mut response = [0; 256];
    let read = timeout(PATIENCE, stream.read(&mut response)).await.unwrap();
    let read = read.unwrap();
    assert!(response[..read].starts_with(b"HTTP/1.1 200"));
}

#[tokio::test]
async fn silent_connections_are_closed_like_slow_heads() {
    let server = start(ok(), &["--http-header-timeout=100ms"]).await;
    let mut silent = TcpStream::connect(server.addr).await.unwrap();
    read_all(&mut silent).await;
}

#[tokio::test]
async fn an_idle_connection_outlives_the_header_timeout() {
    let server = start(ok(), &["--http-header-timeout=50ms"]).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    request(&mut client).await;
    // A proxy reuses the connection after more than the header timeout.
    tokio::time::sleep(Duration::from_millis(200)).await;
    request(&mut client).await;

    // The next head has the header timeout again.
    client.write_all(b"GET / HTTP/1.1\r\nhost:").await.unwrap();
    read_all(&mut client).await;
}

#[tokio::test]
async fn an_idle_connection_is_closed_after_the_idle_timeout() {
    let server = start(
        ok(),
        &["--http-header-timeout=50ms", "--http-idle-timeout=100ms"],
    )
    .await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    request(&mut client).await;
    read_all(&mut client).await;
}

#[tokio::test]
async fn http2_clients_do_not_hold_a_connection() {
    let server = start(ok(), &[]).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")
        .await
        .unwrap();
    let mut rest = Vec::new();
    timeout(PATIENCE, client.read_to_end(&mut rest))
        .await
        .unwrap()
        .ok();
}

#[tokio::test]
async fn drain_finishes_running_requests() {
    let (started, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let (on_start, on_release) = (Arc::clone(&started), Arc::clone(&release));
    let app = Router::new().route(
        "/",
        get(async move || {
            on_start.notify_one();
            on_release.notified().await;
            "finished"
        }),
    );
    let server = start(app, &[]).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client.write_all(REQUEST).await.unwrap();
    timeout(PATIENCE, started.notified()).await.unwrap();

    server.stop.cancel();
    // `accept` owns the listener, so its return also closes the port.
    let connections = timeout(PATIENCE, server.accepting).await.unwrap().unwrap();
    release.notify_one();
    timeout(PATIENCE, connections.shutdown()).await.unwrap();
    assert!(read_all(&mut client).await.ends_with("finished"));
}

#[tokio::test]
async fn connections_over_the_limit_wait_for_a_slot() {
    let server = start(ok(), &["--http-max-connections=1"]).await;
    let holder = TcpStream::connect(server.addr).await.unwrap();
    // Let the server accept the first connection before the second arrives.
    tokio::time::sleep(Duration::from_millis(50)).await;

    let mut waiting = TcpStream::connect(server.addr).await.unwrap();
    waiting.write_all(REQUEST).await.unwrap();
    let early = timeout(Duration::from_millis(100), waiting.readable()).await;
    assert!(early.is_err(), "the second connection must wait");

    drop(holder);
    assert!(read_all(&mut waiting).await.contains("200 OK"));
}
