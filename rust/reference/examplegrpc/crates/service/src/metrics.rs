//! OpenTelemetry metrics. The names follow the semantic conventions.

use std::time::Duration;

use opentelemetry::{
    KeyValue,
    metrics::{Histogram, Meter},
};

// The SDK defaults suit milliseconds.
const SECONDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// Metrics recorded by the service.
#[derive(Debug, Clone)]
pub struct Metrics {
    calls: Histogram<f64>,
}

impl Metrics {
    /// Creates the instruments.
    #[must_use]
    pub fn new(meter: &Meter) -> Self {
        Self {
            calls: meter
                .f64_histogram("rpc.server.call.duration")
                .with_description("Duration of incoming calls")
                .with_unit("s")
                .with_boundaries(SECONDS.to_vec())
                .build(),
        }
    }

    /// Records one call. The method comes from the contract, never from the
    /// path of a request.
    pub(crate) fn record_call(&self, method: &str, status: &'static str, elapsed: Duration) {
        let attributes = [
            KeyValue::new("rpc.system.name", "grpc"),
            KeyValue::new("rpc.method", method.to_owned()),
            KeyValue::new("rpc.status_code", status),
        ];
        self.calls.record(elapsed.as_secs_f64(), &attributes);
    }
}
