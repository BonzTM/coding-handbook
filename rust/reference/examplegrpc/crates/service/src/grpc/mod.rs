//! gRPC transport: decode, call the service, encode.

mod admission;
mod audit;
mod authenticate;
mod contract;
mod error;
mod observe;
mod protect;
mod widgets;

use std::{any::Any, sync::Arc, time::Duration};

use anyhow::Context;
use axum::{
    body::Body,
    http::Response,
    middleware::{from_fn, from_fn_with_state},
};
use examplegrpc_api::{DESCRIPTORS, widget_v1::widget_service_server::WidgetServiceServer};
use examplegrpc_core::{WidgetService, WidgetStore};
use tokio::{fs, net::TcpListener, sync::Semaphore, time::interval};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};
use tonic::{
    Status,
    server::NamedService,
    service::Routes,
    transport::{Certificate, Identity, ServerTlsConfig},
};
use tonic_health::{ServingStatus, server::HealthReporter};
use tower_http::catch_panic::CatchPanicLayer;
use tracing::warn;

use self::{contract::Contract, observe::Observer, widgets::WidgetGrpc};
use crate::{
    auth::Authenticator,
    config::{GrpcConfig, TlsConfig},
    metrics::Metrics,
};

// Finds peers that vanished without closing the connection.
const KEEP_ALIVE: Duration = Duration::from_secs(20);
// Long-lived HTTP/2 connections pin clients to one replica. Closing them
// gracefully lets a load balancer spread clients over new replicas.
const MAX_CONNECTION_AGE: Duration = Duration::from_mins(30);
const HEALTH_INTERVAL: Duration = Duration::from_secs(1);
// `tonic` reports its own limit like a client that went away. The deadline layer
// must end first, also on a busy machine where it starts later.
const OUTER_MARGIN: Duration = Duration::from_secs(1);

type WidgetServer<S> = WidgetServiceServer<WidgetGrpc<S>>;

/// Configured gRPC server.
#[derive(Debug)]
pub struct Server<S> {
    config: GrpcConfig,
    tls: Option<ServerTlsConfig>,
    widgets: WidgetService<S>,
    authenticator: Arc<Authenticator>,
    metrics: Metrics,
}

impl<S: WidgetStore> Server<S> {
    /// Loads TLS material and prepares the server.
    ///
    /// # Errors
    ///
    /// Fails when a configured certificate or key cannot be read.
    pub async fn new(
        config: &GrpcConfig,
        widgets: WidgetService<S>,
        authenticator: Arc<Authenticator>,
        metrics: Metrics,
    ) -> anyhow::Result<Self> {
        let tls = if let Some(files) = &config.tls {
            Some(load_tls(files).await?)
        } else {
            warn!("TLS_MODE=plaintext sends tokens and data unencrypted");
            None
        };
        Ok(Self {
            config: config.clone(),
            tls,
            widgets,
            authenticator,
            metrics,
        })
    }

    /// Serves calls until `stop` is cancelled and running calls finish. From
    /// `draining` on, the health service reports `NOT_SERVING`.
    ///
    /// # Errors
    ///
    /// Fails when the TLS material is unusable or the listener breaks.
    pub async fn serve(
        self,
        listener: TcpListener,
        draining: CancellationToken,
        stop: CancellationToken,
    ) -> anyhow::Result<()> {
        let observer = Observer {
            metrics: self.metrics,
            contract: Arc::new(Contract::load()?),
            trusted_proxies: self.config.trusted_proxies.clone().into(),
        };
        let (reporter, health_service) = tonic_health::server::health_reporter();
        let names = [<WidgetServer<S> as NamedService>::NAME, ""];
        let mut health = Health { reporter, names };
        health.set(ServingStatus::NotServing).await;
        let follow = health
            .clone()
            .follow(Arc::clone(&self.authenticator), draining);
        let _follow = AbortOnDropHandle::new(tokio::spawn(follow));
        let slots = Arc::new(Semaphore::new(self.config.max_concurrent_calls.get()));
        let widgets = WidgetServer::new(WidgetGrpc::new(self.widgets))
            .max_decoding_message_size(self.config.max_message_bytes.get());
        let mut routes = Routes::new(widgets).add_service(health_service);
        if self.config.reflection {
            let reflection = tonic_reflection::server::Builder::configure()
                .register_encoded_file_descriptor_set(DESCRIPTORS)
                .build_v1()?;
            routes = routes.add_service(reflection);
        }
        let routes = routes
            .into_axum_router()
            .layer(from_fn(audit::record))
            .layer(from_fn_with_state(
                self.authenticator,
                authenticate::require_principal,
            ))
            .layer(from_fn_with_state(
                self.config.call_timeout,
                protect::deadline,
            ))
            .layer(from_fn_with_state(slots, protect::overload))
            .layer(CatchPanicLayer::custom(from_panic))
            .layer(from_fn_with_state(observer, observe::call));

        let incoming = admission::admit(listener, self.config.max_connections.get());
        let mut server = tonic::transport::Server::builder()
            .timeout(self.config.call_timeout + OUTER_MARGIN)
            .http2_keepalive_interval(Some(KEEP_ALIVE))
            .max_connection_age(MAX_CONNECTION_AGE);
        if let Some(tls) = self.tls {
            server = server.tls_config(tls).context("configure TLS")?;
        }
        server
            .add_routes(Routes::from(routes))
            .serve_with_incoming_shutdown(incoming, async move {
                stop.cancelled().await;
                health.clear().await;
            })
            .await
            .context("serve gRPC")
    }
}

/// Status of the health service. Clients that balance the load ask only this.
#[derive(Clone)]
struct Health {
    reporter: HealthReporter,
    names: [&'static str; 2],
}

impl Health {
    async fn set(&self, status: ServingStatus) {
        for name in self.names {
            self.reporter.set_service_status(name, status).await;
        }
    }

    /// Gives the answer of `/readyz` until the drain starts.
    async fn follow(self, authenticator: Arc<Authenticator>, draining: CancellationToken) {
        let mut ticks = interval(HEALTH_INTERVAL);
        while draining.run_until_cancelled(ticks.tick()).await.is_some() {
            let status = if authenticator.is_ready() {
                ServingStatus::Serving
            } else {
                ServingStatus::NotServing
            };
            self.set(status).await;
        }
        self.set(ServingStatus::NotServing).await;
    }

    /// Removing the entries ends every `Watch` stream. An open stream would
    /// hold its connection until the grace period ends.
    async fn clear(&mut self) {
        for name in self.names {
            self.reporter.clear_service_status(name).await;
        }
    }
}

async fn load_tls(files: &TlsConfig) -> anyhow::Result<ServerTlsConfig> {
    let cert = read("TLS_CERT_FILE", &files.cert_file).await?;
    let key = read("TLS_KEY_FILE", &files.key_file).await?;
    let mut tls = ServerTlsConfig::new()
        .identity(Identity::from_pem(cert, key))
        .timeout(files.handshake_timeout);
    if let Some(path) = &files.client_ca_file {
        let authorities = read("TLS_CLIENT_CA_FILE", path).await?;
        tls = tls.client_ca_root(Certificate::from_pem(authorities));
    }
    Ok(tls)
}

async fn read(key: &str, path: &std::path::Path) -> anyhow::Result<Vec<u8>> {
    fs::read(path)
        .await
        .with_context(|| format!("read {key} {}", path.display()))
}

/// Converts a caught panic. The panic hook has already logged it.
fn from_panic(_: Box<dyn Any + Send>) -> Response<Body> {
    Status::internal("internal error").into_http()
}
