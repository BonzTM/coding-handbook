//! OpenTelemetry metrics. Every value of an attribute comes from a fixed set.

use std::time::Duration;

use opentelemetry::{
    KeyValue,
    metrics::{Counter, Gauge, Histogram, Meter},
};

// The SDK defaults suit milliseconds.
const SECONDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// Metrics recorded by the worker.
#[derive(Debug, Clone)]
pub struct Metrics {
    processed: Counter<u64>,
    duration: Histogram<f64>,
    ack_failures: Counter<u64>,
    published: Counter<u64>,
    paused: Gauge<u64>,
    dead_letters: Gauge<u64>,
    message_age: Gauge<f64>,
    outbox_age: Gauge<f64>,
}

impl Metrics {
    /// Creates the instruments.
    #[must_use]
    pub fn new(meter: &Meter) -> Self {
        let counter = |name, unit| meter.u64_counter(name).with_unit(unit).build();
        let count = |name, unit| meter.u64_gauge(name).with_unit(unit).build();
        let age = |name| meter.f64_gauge(name).with_unit("s").build();
        Self {
            processed: counter("catalog.message.processed", "{message}"),
            duration: meter
                .f64_histogram("messaging.process.duration")
                .with_unit("s")
                .with_boundaries(SECONDS.to_vec())
                .build(),
            ack_failures: counter("catalog.message.ack_failures", "{message}"),
            published: counter("catalog.event.published", "{event}"),
            paused: count("catalog.consumer.paused", "1"),
            dead_letters: count("catalog.dead_letter.count", "{message}"),
            message_age: age("catalog.message.age"),
            outbox_age: age("catalog.outbox.age"),
        }
    }

    pub(crate) fn record_processed(&self, topic: &str, outcome: &'static str, elapsed: Duration) {
        let attributes = labels(topic, outcome);
        self.processed.add(1, &attributes);
        self.duration.record(elapsed.as_secs_f64(), &attributes);
    }

    pub(crate) fn record_ack_failure(&self) {
        self.ack_failures.add(1, &[]);
    }

    pub(crate) fn record_published(&self, topic: &str, outcome: &'static str) {
        self.published.add(1, &labels(topic, outcome));
    }

    pub(crate) fn set_paused(&self, paused: bool) {
        self.paused.record(paused.into(), &[]);
    }

    pub(crate) fn set_message_age(&self, age: Duration) {
        self.message_age.record(age.as_secs_f64(), &[]);
    }

    pub(crate) fn set_outbox_age(&self, age: Duration) {
        self.outbox_age.record(age.as_secs_f64(), &[]);
    }

    pub(crate) fn set_dead_letters(&self, count: u64) {
        self.dead_letters.record(count, &[]);
    }
}

fn labels(topic: &str, outcome: &'static str) -> [KeyValue; 2] {
    [
        KeyValue::new("messaging.destination.name", topic.to_owned()),
        KeyValue::new("outcome", outcome),
    ]
}
