//! gRPC transport: decode, call the service, encode.

mod admission;
mod audit;
mod authenticate;
mod contract;
mod error;
mod observe;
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
use tokio::{fs, net::TcpListener};
use tokio_util::sync::CancellationToken;
use tonic::{
    Status,
    server::NamedService,
    service::Routes,
    transport::{Certificate, Identity, ServerTlsConfig},
};
use tonic_health::ServingStatus;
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
        let (mut health, health_service) = tonic_health::server::health_reporter();
        health.set_serving::<WidgetServer<S>>().await;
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
            .layer(CatchPanicLayer::custom(from_panic))
            .layer(from_fn_with_state(observer, observe::call));

        let incoming = admission::admit(listener, self.config.max_connections.get());
        let mut server = tonic::transport::Server::builder()
            .timeout(self.config.call_timeout)
            .http2_keepalive_interval(Some(KEEP_ALIVE))
            .max_connection_age(MAX_CONNECTION_AGE);
        if let Some(tls) = self.tls {
            server = server.tls_config(tls).context("configure TLS")?;
        }
        server
            .add_routes(Routes::from(routes))
            .serve_with_incoming_shutdown(incoming, async move {
                draining.cancelled().await;
                health.set_not_serving::<WidgetServer<S>>().await;
                health
                    .set_service_status("", ServingStatus::NotServing)
                    .await;
                stop.cancelled().await;
                // Removing the entries ends every `Watch` stream. An open
                // stream would hold its connection until the grace period ends.
                for service in [<WidgetServer<S> as NamedService>::NAME, ""] {
                    health.clear_service_status(service).await;
                }
            })
            .await
            .context("serve gRPC")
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
