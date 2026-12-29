//! Builders shared by the test modules.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering::SeqCst},
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
};
use exampleservice::{
    auth::Authenticator,
    config::{AuthConfig, Cli, Config, DatabaseConfig, StorageConfig},
    http::{AppState, StorageCheck, router},
    metrics::Metrics,
};
use exampleservice_core::{
    Ambient, CreateOutcome, Cursor, MemoryStore, NewWidget, StoreError, TenantId, Widget, WidgetId,
    WidgetService, WidgetStore,
};
use http_body_util::BodyExt;
use jiff::Timestamp;
use opentelemetry::metrics::MeterProvider;
use opentelemetry_sdk::metrics::{
    InMemoryMetricExporter, SdkMeterProvider,
    data::{AggregatedMetrics, HistogramDataPoint, MetricData, ScopeMetrics},
};
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;

/// A fixed instant, and identifiers that count up.
#[derive(Debug, Default)]
pub(crate) struct Fixed(AtomicU64);

impl Ambient for Fixed {
    fn now(&self) -> Timestamp {
        "2026-01-02T03:04:05Z".parse().unwrap()
    }

    fn new_widget_id(&self) -> WidgetId {
        WidgetId::new(Uuid::from_u128(self.0.fetch_add(1, SeqCst).into()))
    }
}

pub(crate) fn config(flags: &[&str]) -> Config {
    let base = ["--app-env=test", "--storage=memory", "--auth-enabled=false"];
    let cli = Cli::parse_flags(&[&base[..], flags].concat()).unwrap();
    Config::load(cli.args, &|_| None).unwrap()
}

/// Database settings of a service that uses `PostgreSQL`.
pub(crate) fn postgres_config(url: &str, flags: &[&str]) -> DatabaseConfig {
    let base = ["--app-env=test", "--auth-enabled=false"];
    let cli = Cli::parse_flags(&[&base[..], flags].concat()).unwrap();
    let config = Config::load(cli.args, &|_| Some(url.to_owned()));
    match config.unwrap().storage {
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
    pub(crate) draining: CancellationToken,
    meters: SdkMeterProvider,
    exported: InMemoryMetricExporter,
}

impl App {
    pub(crate) fn new<S: WidgetStore>(store: S, authenticator: Authenticator) -> Self {
        Self::with_flags(store, authenticator, &[])
    }

    pub(crate) fn with_flags<S: WidgetStore>(
        store: S,
        authenticator: Authenticator,
        flags: &[&str],
    ) -> Self {
        let exported = InMemoryMetricExporter::default();
        let meters = SdkMeterProvider::builder();
        let meters = meters.with_periodic_exporter(exported.clone()).build();
        let draining = CancellationToken::new();
        let state = AppState {
            widgets: Arc::new(WidgetService::new(store, Arc::new(Fixed::default()))),
            authenticator: Arc::new(authenticator),
            metrics: Metrics::new(&meters.meter("test")),
            storage: Arc::new(StorageCheck::default()),
            draining: draining.clone(),
        };
        Self {
            router: router(state, &config(flags).http),
            draining,
            meters,
            exported,
        }
    }

    /// Returns one line for each series of the request metric, such as
    /// `GET /widgets/{id} 404: 1`.
    pub(crate) fn request_counts(&self) -> Vec<String> {
        self.meters.force_flush().unwrap();
        let exports = self.exported.get_finished_metrics().unwrap();
        let scopes = exports.last().unwrap().scope_metrics();
        let mut metrics = scopes.flat_map(ScopeMetrics::metrics);
        let metric = metrics.find(|metric| metric.name() == "http.server.request.duration");
        let AggregatedMetrics::F64(MetricData::Histogram(durations)) = metric.unwrap().data()
        else {
            panic!("the durations must be a histogram");
        };
        let mut lines: Vec<_> = durations.data_points().map(series).collect();
        lines.sort();
        lines
    }

    pub(crate) fn local<S: WidgetStore>(store: S) -> Self {
        let authenticator = Authenticator::new(&AuthConfig::Disabled).unwrap().0;
        Self::new(store, authenticator)
    }

    pub(crate) fn in_memory() -> Self {
        Self::local(MemoryStore::default())
    }

    /// Sends a request that is not awaited here.
    pub(crate) fn router(&self) -> Router {
        self.router.clone()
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

fn series(point: &HistogramDataPoint<f64>) -> String {
    let value = |name: &str| {
        let mut attributes = point.attributes();
        let found = attributes.find(|attribute| attribute.key.as_str() == name);
        found.map_or("-".to_owned(), |attribute| attribute.value.to_string())
    };
    format!(
        "{} {} {}: {}",
        value("http.request.method"),
        value("http.route"),
        value("http.response.status_code"),
        point.count()
    )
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

    async fn get(&self, _: &TenantId, _: WidgetId) -> Result<Option<Widget>, StoreError> {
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

    async fn purge_expired_keys(&self, _: Timestamp, _: u16) -> Result<u64, StoreError> {
        self.fail().await
    }

    async fn ping(&self) -> Result<(), StoreError> {
        self.fail().await
    }
}
