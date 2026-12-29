//! Background work owned by the process.

use std::{error::Error, sync::Arc, time::Duration};

use exampleservice_core::{WidgetError, WidgetService, WidgetStore};
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};

use crate::metrics::Metrics;

const PURGE_INTERVAL: Duration = Duration::from_mins(10);
/// Rows per statement. A large delete would hold its locks for a long time.
const PURGE_BATCH: u16 = 1000;

/// Deletes expired idempotency records until `stop` is cancelled.
///
/// The delete is idempotent, so every replica can run this loop.
pub(crate) async fn purge_expired_keys<S: WidgetStore>(
    widgets: Arc<WidgetService<S>>,
    metrics: Metrics,
    stop: CancellationToken,
) {
    let mut ticks = interval(PURGE_INTERVAL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    while stop.run_until_cancelled(ticks.tick()).await.is_some() {
        match purge(&widgets, &stop).await {
            Ok(removed) => {
                metrics.record_purge();
                debug!(removed, "purged expired idempotency keys");
            }
            Err(error) => {
                error!(
                    error_type = "storage",
                    error = &error as &dyn Error,
                    "purge failed; will retry"
                );
            }
        }
    }
}

async fn purge<S: WidgetStore>(
    widgets: &WidgetService<S>,
    stop: &CancellationToken,
) -> Result<u64, WidgetError> {
    let mut total = 0;
    while !stop.is_cancelled() {
        let removed = widgets.purge_expired_keys(PURGE_BATCH).await?;
        total += removed;
        if removed < u64::from(PURGE_BATCH) {
            break;
        }
    }
    Ok(total)
}
