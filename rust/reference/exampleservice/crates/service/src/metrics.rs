//! Prometheus metrics. The registry is owned by this value, never global.

use std::{fmt, sync::Arc, time::Duration};

pub use prometheus_client::encoding::prometheus_text::CONTENT_TYPE;
use prometheus_client::{
    collector::Collector,
    encoding::{DescriptorEncoder, EncodeLabelSet, EncodeMetric, prometheus_text},
    metrics::{family::Family, gauge::ConstGauge, histogram::Histogram},
    registry::{Registry, Unit},
};
use sqlx::PgPool;

// Spans 5 ms to 10 s, the default request timeout.
const LATENCY_BUCKETS: [f64; 11] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// Labels of one request. Every value comes from a fixed set.
#[derive(Debug, Clone, PartialEq, Eq, Hash, EncodeLabelSet)]
pub(crate) struct RequestLabels {
    pub(crate) method: &'static str,
    /// Route template such as `/widgets/{id}`, never the raw path.
    pub(crate) route: String,
    pub(crate) status: u16,
}

/// Metrics recorded by the service.
#[derive(Debug, Clone)]
pub struct Metrics {
    registry: Arc<Registry>,
    requests: Family<RequestLabels, Histogram, fn() -> Histogram>,
}

impl Metrics {
    /// Registers every metric. Pool gauges are added when a pool exists.
    #[must_use]
    pub fn new(pool: Option<PgPool>) -> Self {
        let latency: fn() -> Histogram = || Histogram::new(LATENCY_BUCKETS);
        let requests = Family::new_with_constructor(latency);
        let mut registry = Registry::default();
        registry.register_with_unit(
            "http_server_request_duration",
            "Time to produce a response",
            Unit::Seconds,
            requests.clone(),
        );
        if let Some(pool) = pool {
            registry.register_collector(Box::new(PoolGauges(pool)));
        }
        Self {
            registry: Arc::new(registry),
            requests,
        }
    }

    pub(crate) fn record_request(&self, labels: &RequestLabels, elapsed: Duration) {
        self.requests
            .get_or_create(labels)
            .observe(elapsed.as_secs_f64());
    }

    pub(crate) fn encode(&self) -> Result<String, fmt::Error> {
        let mut text = String::new();
        prometheus_text::encode(&mut text, &self.registry)?;
        Ok(text)
    }
}

/// Reads pool state at scrape time, so the gauges cannot drift.
#[derive(Debug)]
struct PoolGauges(PgPool);

impl Collector for PoolGauges {
    fn encode(&self, mut encoder: DescriptorEncoder) -> Result<(), fmt::Error> {
        let idle = u32::try_from(self.0.num_idle()).unwrap_or(u32::MAX);
        let readings = [
            ("db_pool_connections", "Open connections", self.0.size()),
            ("db_pool_idle_connections", "Connections not in use", idle),
            (
                "db_pool_max_connections",
                "Configured connection limit",
                self.0.options().get_max_connections(),
            ),
        ];
        for (name, help, value) in readings {
            let gauge = ConstGauge::new(i64::from(value));
            let metric = encoder.encode_descriptor(name, help, None, gauge.metric_type())?;
            gauge.encode(metric)?;
        }
        Ok(())
    }
}
