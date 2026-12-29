//! OpenTelemetry metrics. The names follow the semantic conventions.

use std::time::Duration;

use jiff::Timestamp;
use opentelemetry::{
    KeyValue,
    metrics::{Gauge, Histogram, Meter},
};
use sqlx::PgPool;

// The SDK defaults suit milliseconds. These are the boundaries of the semantic
// conventions, and 0.3 for a latency objective of 300 ms.
const SECONDS: [f64; 15] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.3, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// Metrics recorded by the service.
#[derive(Debug, Clone)]
pub struct Metrics {
    requests: Histogram<f64>,
    purged: Gauge<f64>,
}

impl Metrics {
    /// Creates the instruments.
    #[must_use]
    pub fn new(meter: &Meter) -> Self {
        Self {
            requests: meter
                .f64_histogram("http.server.request.duration")
                .with_description("Duration of HTTP server requests")
                .with_unit("s")
                .with_boundaries(SECONDS.to_vec())
                .build(),
            purged: meter
                .f64_gauge("widgets.key_purge.last_success")
                .with_description("Unix time of the last purge of expired idempotency keys")
                .with_unit("s")
                .build(),
        }
    }

    /// Records one request. Every value comes from a fixed set. The route is a
    /// template such as `/widgets/{id}`, never the raw path.
    pub(crate) fn record_request(
        &self,
        method: &'static str,
        route: Option<&str>,
        status: u16,
        elapsed: Duration,
    ) {
        let mut attributes = vec![
            KeyValue::new("http.request.method", method),
            KeyValue::new("http.response.status_code", i64::from(status)),
        ];
        attributes.extend(route.map(|route| KeyValue::new("http.route", route.to_owned())));
        self.requests.record(elapsed.as_secs_f64(), &attributes);
    }

    pub(crate) fn record_purge(&self) {
        self.purged
            .record(Timestamp::now().as_duration().as_secs_f64(), &[]);
    }
}

/// Reports the state of the pool at each export, so the numbers cannot drift.
pub(crate) fn observe_pool(meter: &Meter, pool: PgPool) {
    let name = || KeyValue::new("db.client.connection.pool.name", "main");
    let limit = pool.options().get_max_connections();
    meter
        .i64_observable_up_down_counter("db.client.connection.count")
        .with_unit("{connection}")
        .with_callback(move |observer| {
            let idle = i64::try_from(pool.num_idle()).unwrap_or(i64::MAX);
            let used = i64::from(pool.size()).saturating_sub(idle);
            for (state, count) in [("idle", idle), ("used", used)] {
                let state = KeyValue::new("db.client.connection.state", state);
                observer.observe(count, &[name(), state]);
            }
        })
        .build();
    meter
        .i64_observable_up_down_counter("db.client.connection.max")
        .with_unit("{connection}")
        .with_callback(move |observer| observer.observe(limit.into(), &[name()]))
        .build();
}
