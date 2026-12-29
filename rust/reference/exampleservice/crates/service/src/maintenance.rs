//! Background work owned by the process.

use std::{sync::Arc, time::Duration};

use exampleservice_core::{WidgetService, WidgetStore};
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error};

const PURGE_INTERVAL: Duration = Duration::from_mins(10);

/// Deletes expired idempotency records until `stop` is cancelled.
///
/// The delete is idempotent, so every replica can run this loop.
pub(crate) async fn purge_expired_keys<S: WidgetStore>(
    widgets: Arc<WidgetService<S>>,
    stop: CancellationToken,
) {
    let mut ticks = interval(PURGE_INTERVAL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    while stop.run_until_cancelled(ticks.tick()).await.is_some() {
        match widgets.purge_expired_keys().await {
            Ok(removed) => debug!(removed, "purged expired idempotency keys"),
            Err(error) => {
                error!(
                    error = &error as &dyn std::error::Error,
                    "purge failed; will retry"
                );
            }
        }
    }
}
