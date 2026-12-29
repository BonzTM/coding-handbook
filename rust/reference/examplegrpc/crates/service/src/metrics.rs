//! Prometheus metrics. The registry is owned by this value, never global.

use std::{fmt, sync::Arc, time::Duration};

pub(crate) use prometheus_client::encoding::prometheus_text::CONTENT_TYPE;
use prometheus_client::{
    encoding::{EncodeLabelSet, prometheus_text},
    metrics::{family::Family, histogram::Histogram},
    registry::{Registry, Unit},
};

// Spans 1 ms to 10 s, the default call timeout.
const LATENCY_BUCKETS: [f64; 11] = [
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 5.0, 10.0,
];

/// Labels of one call. Every value comes from a fixed set.
#[derive(Debug, Clone, PartialEq, Eq, Hash, EncodeLabelSet)]
pub(crate) struct CallLabels {
    pub(crate) method: String,
    pub(crate) code: String,
}

/// Metrics recorded by the service.
#[derive(Debug, Clone)]
pub struct Metrics {
    registry: Arc<Registry>,
    calls: Family<CallLabels, Histogram, fn() -> Histogram>,
}

impl Default for Metrics {
    fn default() -> Self {
        let latency: fn() -> Histogram = || Histogram::new(LATENCY_BUCKETS);
        let calls = Family::new_with_constructor(latency);
        let mut registry = Registry::default();
        registry.register_with_unit(
            "rpc_server_call_duration",
            "Time to complete a call",
            Unit::Seconds,
            calls.clone(),
        );
        Self {
            registry: Arc::new(registry),
            calls,
        }
    }
}

impl Metrics {
    pub(crate) fn record_call(&self, labels: &CallLabels, elapsed: Duration) {
        self.calls
            .get_or_create(labels)
            .observe(elapsed.as_secs_f64());
    }

    /// Renders the metrics in the Prometheus text format.
    ///
    /// # Errors
    ///
    /// Fails when a metric cannot be formatted.
    pub fn encode(&self) -> Result<String, fmt::Error> {
        let mut text = String::new();
        prometheus_text::encode(&mut text, &self.registry)?;
        Ok(text)
    }
}
