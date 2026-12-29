//! Metrics of the connection pool, with the names of the semantic conventions.

use opentelemetry::{KeyValue, metrics::Meter};
use sqlx::PgPool;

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
