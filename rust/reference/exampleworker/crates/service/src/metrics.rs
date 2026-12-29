//! Prometheus metrics. The registry is owned by this value, never global.

use std::{fmt, sync::Arc};

pub(crate) use prometheus_client::encoding::prometheus_text::CONTENT_TYPE;
use prometheus_client::{
    encoding::{EncodeLabelSet, prometheus_text},
    metrics::{counter::Counter, family::Family},
    registry::Registry,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, EncodeLabelSet)]
struct OutcomeLabels {
    outcome: &'static str,
}

/// Metrics recorded by the worker.
#[derive(Debug, Clone)]
pub struct Metrics {
    registry: Arc<Registry>,
    consumed: Family<OutcomeLabels, Counter>,
    retries: Counter,
    published: Family<OutcomeLabels, Counter>,
}

impl Default for Metrics {
    fn default() -> Self {
        let consumed = Family::default();
        let retries = Counter::default();
        let published = Family::default();
        let mut registry = Registry::default();
        // The exporter adds the `_total` suffix.
        registry.register(
            "events_consumed",
            "Events settled, by outcome",
            consumed.clone(),
        );
        registry.register(
            "event_retries",
            "Attempts that failed and will be retried",
            retries.clone(),
        );
        registry.register(
            "outbox_published",
            "Outbox records sent to the broker, by outcome",
            published.clone(),
        );
        Self {
            registry: Arc::new(registry),
            consumed,
            retries,
            published,
        }
    }
}

impl Metrics {
    pub(crate) fn record_consumed(&self, outcome: &'static str) {
        self.consumed
            .get_or_create(&OutcomeLabels { outcome })
            .inc();
    }

    pub(crate) fn record_retry(&self) {
        self.retries.inc();
    }

    pub(crate) fn record_published(&self, outcome: &'static str) {
        self.published
            .get_or_create(&OutcomeLabels { outcome })
            .inc();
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
