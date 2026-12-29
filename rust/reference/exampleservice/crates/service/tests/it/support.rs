//! Builders shared by the test modules.

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use clap::Parser;
use exampleservice::{
    auth::Authenticator,
    config::{AuthConfig, Cli, Config, DatabaseConfig, StorageConfig},
    http::{AppState, router},
    metrics::Metrics,
};
use exampleservice_core::{
    Clock, CreateOutcome, Cursor, MemoryStore, NewWidget, StoreError, TenantId, Widget, WidgetId,
    WidgetService, WidgetStore,
};
use http_body_util::BodyExt;
use jiff::Timestamp;
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

#[derive(Debug)]
pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        "2026-01-02T03:04:05Z".parse().unwrap()
    }
}

pub(crate) fn config(flags: &[&str]) -> Config {
    let base = [
        "exampleservice",
        "--app-env=test",
        "--storage=memory",
        "--auth-mode=local-dev",
    ];
    let cli = Cli::try_parse_from(base.iter().chain(flags)).unwrap();
    Config::try_from(cli.args).unwrap()
}

/// Database settings of a service that uses `PostgreSQL`.
pub(crate) fn postgres_config(flags: &[&str]) -> DatabaseConfig {
    let base = ["exampleservice", "--app-env=test", "--auth-mode=local-dev"];
    let cli = Cli::try_parse_from(base.iter().chain(flags)).unwrap();
    match Config::try_from(cli.args).unwrap().storage {
        StorageConfig::Postgres(database) => *database,
        StorageConfig::Memory => panic!("the default storage is PostgreSQL"),
    }
}

pub(crate) struct Reply {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) body: String,
}

impl Reply {
    pub(crate) fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

/// The router under test, called in process.
pub(crate) struct App {
    router: Router,
    pub(crate) stopping: CancellationToken,
}

impl App {
    pub(crate) fn new<S: WidgetStore>(store: S, authenticator: Authenticator) -> Self {
        let stopping = CancellationToken::new();
        let config = config(&[]);
        let widgets = WidgetService::new(store, Arc::new(FixedClock), config.idempotency_ttl);
        let state = AppState {
            widgets: Arc::new(widgets),
            authenticator: Arc::new(authenticator),
            metrics: Metrics::new(None),
            stopping: stopping.clone(),
        };
        Self {
            router: router(state, &config.http),
            stopping,
        }
    }

    pub(crate) fn local<S: WidgetStore>(store: S) -> Self {
        let authenticator = Authenticator::new(&AuthConfig::LocalDev).unwrap().0;
        Self::new(store, authenticator)
    }

    pub(crate) fn in_memory() -> Self {
        Self::local(MemoryStore::default())
    }

    pub(crate) async fn send(&self, request: Request<Body>) -> Reply {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8(bytes.to_vec()).unwrap(),
        }
    }

    pub(crate) async fn get(&self, path: &str) -> Reply {
        self.send(Request::get(path).body(Body::empty()).unwrap())
            .await
    }

    pub(crate) async fn create(&self, key: &str, body: &str) -> Reply {
        self.send(create_request(key, body)).await
    }
}

pub(crate) fn create_request(key: &str, body: &str) -> Request<Body> {
    Request::post("/widgets")
        .header("content-type", "application/json")
        .header("idempotency-key", key)
        .body(Body::from(body.to_owned()))
        .unwrap()
}

/// Store that misbehaves in one chosen way.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FaultyStore {
    Unavailable,
    Hangs,
    Panics,
}

impl FaultyStore {
    async fn fail<T>(self) -> Result<T, StoreError> {
        match self {
            Self::Unavailable => Err(StoreError::Unavailable("password=hunter2 refused".into())),
            Self::Hangs => std::future::pending().await,
            Self::Panics => panic!("store bug"),
        }
    }
}

impl WidgetStore for FaultyStore {
    async fn create(&self, _: NewWidget) -> Result<CreateOutcome, StoreError> {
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

    async fn purge_expired_keys(&self, _: Timestamp) -> Result<u64, StoreError> {
        self.fail().await
    }

    async fn ping(&self) -> Result<(), StoreError> {
        self.fail().await
    }
}
