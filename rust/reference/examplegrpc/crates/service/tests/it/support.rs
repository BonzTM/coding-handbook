//! Builders shared by the test modules.

use std::{net::SocketAddr, sync::Arc};

use examplegrpc::{
    Metrics,
    auth::Authenticator,
    config::{AuthConfig, Cli, Config},
    grpc::Server,
};
use examplegrpc_api::widget_v1::{CreateWidgetRequest, widget_service_client::WidgetServiceClient};
use examplegrpc_core::{
    Clock, Cursor, StoreError, TenantId, Widget, WidgetId, WidgetService, WidgetStore,
};
use jiff::Timestamp;
use tokio::{net::TcpListener, sync::Notify, task::JoinHandle};
use tokio_util::sync::CancellationToken;
use tonic::transport::Channel;

use crate::{
    issuer::{Issuer, refresh},
    meters::Meters,
};

const LOCAL: [&str; 3] = [
    "--app-env=test",
    "--tls-mode=plaintext",
    "--auth-enabled=false",
];

#[derive(Debug)]
struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        "2026-01-02T03:04:05Z".parse().unwrap()
    }
}

/// Server listening on a loopback port.
pub(crate) struct Running {
    pub(crate) addr: SocketAddr,
    pub(crate) meters: Meters,
    pub(crate) draining: CancellationToken,
    pub(crate) stop: CancellationToken,
    pub(crate) serving: JoinHandle<anyhow::Result<()>>,
}

pub(crate) async fn start<S: WidgetStore>(store: S, flags: &[&str]) -> anyhow::Result<Running> {
    start_with(store, flags, None).await
}

/// Starts a server that accepts tokens of the issuer.
pub(crate) async fn start_with<S: WidgetStore>(
    store: S,
    flags: &[&str],
    issuer: Option<&Issuer>,
) -> anyhow::Result<Running> {
    // The real key source is on loopback and replaces this one below.
    let tokens = [
        "--auth-issuer=https://issuer.test",
        "--auth-audience=widgets",
    ];
    let flags = [flags, if issuer.is_some() { &tokens } else { &[] }].concat();
    let mut config = Config::try_from(Cli::parse_flags(&flags)?)?;
    if let Some(issuer) = issuer {
        config.auth = AuthConfig::Tokens(issuer.config.clone());
    }
    let meters = Meters::default();
    let metrics = Metrics::new(&meters.meter());
    let widgets = WidgetService::new(store, Arc::new(FixedClock));
    let (authenticator, refresher) = Authenticator::new(&config.auth)?;
    let caller = Arc::new(authenticator);
    let server = Server::new(&config.grpc, widgets, Arc::clone(&caller), metrics).await?;
    if refresher.is_some() {
        refresh(refresher);
        // A test that holds the keys back wants a server that is not ready.
        let held = issuer.is_some_and(|issuer| issuer.published.keys.try_lock().is_err());
        while !held && !caller.is_ready() {
            tokio::task::yield_now().await;
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let (draining, stop) = (CancellationToken::new(), CancellationToken::new());
    Ok(Running {
        addr,
        meters,
        serving: tokio::spawn(server.serve(listener, draining.clone(), stop.clone())),
        draining,
        stop,
    })
}

/// Starts a plaintext server that accepts every caller.
pub(crate) async fn start_local<S: WidgetStore>(store: S, flags: &[&str]) -> Running {
    start(store, &[&LOCAL[..], flags].concat()).await.unwrap()
}

impl Running {
    /// Returns one line for each series, such as `Service/Method NOT_FOUND: 1`.
    pub(crate) fn call_counts(&self) -> Vec<String> {
        let attributes = ["rpc.method", "rpc.status_code"];
        self.meters.read("rpc.server.call.duration", &attributes)
    }

    /// Stops without a drain delay.
    pub(crate) fn stop(&self) {
        self.draining.cancel();
        self.stop.cancel();
    }

    pub(crate) async fn client(&self) -> WidgetServiceClient<Channel> {
        let url = format!("http://{}", self.addr);
        WidgetServiceClient::connect(url).await.unwrap()
    }
}

pub(crate) fn create(id: &str, name: &str) -> CreateWidgetRequest {
    CreateWidgetRequest {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

/// Store that misbehaves in one chosen way.
#[derive(Debug, Clone)]
pub(crate) enum FaultyStore {
    Unavailable,
    /// A statement has a bug.
    Faulty,
    Hangs,
    Panics,
    /// Signals the first, then fails once the second is signalled.
    Held(Arc<Notify>, Arc<Notify>),
}

impl FaultyStore {
    async fn fail<T>(&self) -> Result<T, StoreError> {
        match self {
            Self::Unavailable => Err(StoreError::Unavailable("password=hunter2 refused".into())),
            Self::Faulty => Err(StoreError::Fault("password=hunter2 refused".into())),
            Self::Hangs => std::future::pending().await,
            Self::Panics => panic!("store bug"),
            Self::Held(started, release) => {
                started.notify_one();
                release.notified().await;
                Err(StoreError::Unavailable("released".into()))
            }
        }
    }
}

impl WidgetStore for FaultyStore {
    async fn create(&self, _: &Widget) -> Result<(), StoreError> {
        self.fail().await
    }

    async fn get(&self, _: &TenantId, _: &WidgetId) -> Result<Option<Widget>, StoreError> {
        self.fail().await
    }

    async fn list(
        &self,
        _: &TenantId,
        _: Option<&Cursor>,
        _: u16,
    ) -> Result<Vec<Widget>, StoreError> {
        self.fail().await
    }
}
