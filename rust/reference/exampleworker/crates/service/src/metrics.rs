//! Prometheus metrics. The registry is owned by this value, never global.

use std::{
    fmt,
    sync::{Arc, atomic::AtomicU64},
    time::Duration,
};

pub(crate) use prometheus_client::encoding::prometheus_text::CONTENT_TYPE;
use prometheus_client::{
    encoding::{EncodeLabelSet, prometheus_text},
    metrics::{counter::Counter, family::Family, gauge::Gauge, histogram::Histogram},
    registry::{Registry, Unit},
};

const BUCKETS: [f64; 11] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

#[derive(Debug, Clone, PartialEq, Eq, Hash, EncodeLabelSet)]
struct MessageLabels {
    topic: String,
    outcome: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, EncodeLabelSet)]
struct OutcomeLabels {
    outcome: &'static str,
}

/// Metrics recorded by the worker.
#[derive(Debug, Clone)]
pub struct Metrics {
    registry: Arc<Registry>,
    consumed: Family<MessageLabels, Histogram, fn() -> Histogram>,
    ack_failures: Counter,
    published: Family<OutcomeLabels, Counter>,
    paused: Gauge,
    parked: Gauge,
    oldest: Gauge<f64, AtomicU64>,
    outbox: Gauge<f64, AtomicU64>,
}

impl Default for Metrics {
    fn default() -> Self {
        let duration: fn() -> Histogram = || Histogram::new(BUCKETS);
        let consumed = Family::new_with_constructor(duration);
        let (ack_failures, published) = (Counter::default(), Family::default());
        let (paused, parked) = (Gauge::default(), Gauge::default());
        let (oldest, outbox) = (Gauge::default(), Gauge::default());
        let mut registry = Registry::default();
        registry.register_with_unit(
            "event_process_duration",
            "Time to handle a message, by topic and outcome",
            Unit::Seconds,
            Family::clone(&consumed),
        );
        // The exporter adds the `_total` suffix.
        registry.register(
            "event_ack_failures",
            "Failed acks",
            Counter::clone(&ack_failures),
        );
        registry.register(
            "outbox_published",
            "Outbox messages",
            Family::clone(&published),
        );
        registry.register("consumer_paused", "1 in an outage", Gauge::clone(&paused));
        registry.register("dead_letters", "Parked messages", Gauge::clone(&parked));
        registry.register_with_unit(
            "event_oldest_waiting",
            "Age of the oldest message that waits",
            Unit::Seconds,
            Gauge::clone(&oldest),
        );
        registry.register_with_unit(
            "outbox_oldest_waiting",
            "Age of the oldest message in the outbox",
            Unit::Seconds,
            Gauge::clone(&outbox),
        );
        Self {
            registry: Arc::new(registry),
            consumed,
            ack_failures,
            published,
            paused,
            parked,
            oldest,
            outbox,
        }
    }
}

impl Metrics {
    pub(crate) fn record_consumed(&self, topic: &str, outcome: &'static str, elapsed: Duration) {
        let topic = topic.to_owned();
        self.consumed
            .get_or_create(&MessageLabels { topic, outcome })
            .observe(elapsed.as_secs_f64());
    }

    pub(crate) fn record_ack_failure(&self) {
        self.ack_failures.inc();
    }

    pub(crate) fn record_published(&self, outcome: &'static str) {
        self.published
            .get_or_create(&OutcomeLabels { outcome })
            .inc();
    }

    pub(crate) fn set_paused(&self, paused: bool) {
        self.paused.set(i64::from(paused));
    }

    pub(crate) fn set_oldest_waiting(&self, age: Duration) {
        self.oldest.set(age.as_secs_f64());
    }

    pub(crate) fn set_outbox_age(&self, age: Duration) {
        self.outbox.set(age.as_secs_f64());
    }

    pub(crate) fn set_parked(&self, parked: u64) {
        self.parked.set(i64::try_from(parked).unwrap_or(i64::MAX));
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
