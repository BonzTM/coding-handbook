//! Background work owned by the process.

use std::{error::Error, time::Duration};

use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

use crate::{
    db::PgStore,
    messaging::{Broker, EventStore, Outbox},
    metrics::Metrics,
};

const BACKLOG_INTERVAL: Duration = Duration::from_secs(15);
const PURGE_INTERVAL: Duration = Duration::from_hours(1);
const PURGE_BATCH: u16 = 1000;
/// One day longer than the stream keeps events.
const INBOX_DAYS: i32 = 8;

/// Measures the backlog until `stop` is cancelled. A consumer that waits for
/// storage reports no failures, so only these numbers show the problem.
pub(crate) async fn observe_backlog<B: Broker, S: EventStore + Outbox>(
    broker: B,
    store: S,
    metrics: Metrics,
    stop: CancellationToken,
) {
    let mut ticks = interval(BACKLOG_INTERVAL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    while stop.run_until_cancelled(ticks.tick()).await.is_some() {
        match broker.oldest_waiting().await {
            Ok(age) => metrics.set_message_age(age),
            Err(error) => warn!(
                error_type = "broker",
                error = &error as &dyn Error,
                "cannot read the backlog"
            ),
        }
        match store.age().await {
            Ok(age) => metrics.set_outbox_age(age),
            Err(error) => warn!(
                error_type = "storage",
                error = &error as &dyn Error,
                "cannot read the outbox"
            ),
        }
        match store.parked().await {
            Ok(parked) => metrics.set_dead_letters(parked),
            Err(error) => warn!(
                error_type = "storage",
                error = &error as &dyn Error,
                "cannot count dead letters"
            ),
        }
    }
}

/// Deletes old inbox rows until `stop` is cancelled.
///
/// Each statement deletes a limited number of rows. One statement for a large
/// backlog would reach its time limit every time and never make progress.
pub(crate) async fn purge_inbox(store: PgStore, stop: CancellationToken) {
    let mut ticks = interval(PURGE_INTERVAL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    while stop.run_until_cancelled(ticks.tick()).await.is_some() {
        loop {
            match store.purge_inbox(INBOX_DAYS, PURGE_BATCH.into()).await {
                Ok(removed) => {
                    debug!(removed, "purged inbox rows");
                    if removed < PURGE_BATCH.into() || stop.is_cancelled() {
                        break;
                    }
                }
                Err(error) => {
                    warn!(
                        error_type = "storage",
                        error = &error as &dyn Error,
                        "purge failed; will retry"
                    );
                    break;
                }
            }
        }
    }
}
