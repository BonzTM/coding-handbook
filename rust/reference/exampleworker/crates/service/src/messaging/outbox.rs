//! The transactional outbox and the relay that publishes it.

use std::{collections::HashMap, num::NonZeroUsize, sync::Arc, time::Duration};

use exampleworker_core::{Clock, StorageError};
use jiff::Timestamp;
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::error;

use super::broker::{Broker, BrokerError, Message};
use crate::metrics::Metrics;

/// An event stored in the same transaction as the change it describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxRecord {
    /// Event id. Consumers use it to drop duplicates.
    pub id: String,
    /// Message to publish.
    pub message: Message,
}

impl OutboxRecord {
    /// Builds a record without headers.
    #[must_use]
    pub fn new(id: &str, body: &str) -> Self {
        Self {
            id: id.to_owned(),
            message: Message {
                body: body.to_owned(),
                headers: HashMap::new(),
            },
        }
    }
}

/// Records waiting to be published.
pub trait Outbox: Send + Sync + 'static {
    /// Returns up to `limit` unsent records, oldest first.
    fn pending(
        &self,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<OutboxRecord>, StorageError>> + Send;

    /// Marks a record as sent.
    fn mark_sent(
        &self,
        id: &str,
        at: Timestamp,
    ) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Publishes outbox records in order.
#[derive(Debug)]
pub struct Relay<O, B> {
    /// Records to publish.
    pub outbox: O,
    /// Destination.
    pub broker: B,
    /// Source of the current instant.
    pub clock: Arc<dyn Clock>,
    /// Outcome counters.
    pub metrics: Metrics,
    /// Time between scans.
    pub interval: Duration,
    /// Largest number of records per scan.
    pub batch: NonZeroUsize,
}

#[derive(Debug, thiserror::Error)]
enum RelayError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Broker(#[from] BrokerError),
}

impl<O: Outbox, B: Broker> Relay<O, B> {
    /// Publishes pending records until `stop` is cancelled, then once more.
    ///
    /// # Errors
    ///
    /// Never fails today. A failed scan is logged and repeated.
    pub async fn run(&self, stop: CancellationToken) -> anyhow::Result<()> {
        let mut ticks = interval(self.interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        while stop.run_until_cancelled(ticks.tick()).await.is_some() {
            self.scan().await;
        }
        self.scan().await;
        Ok(())
    }

    async fn scan(&self) {
        if let Err(error) = self.publish_batch().await {
            self.metrics.record_published("failed");
            error!(
                error = &error as &dyn std::error::Error,
                "outbox scan failed; will retry"
            );
        }
    }

    /// Stops at the first failure, so later records never overtake earlier
    /// ones. A crash after `publish` and before `mark_sent` publishes the
    /// record again, which consumers detect by its id.
    async fn publish_batch(&self) -> Result<(), RelayError> {
        for record in self.outbox.pending(self.batch.get()).await? {
            self.broker.publish(record.message).await?;
            self.outbox.mark_sent(&record.id, self.clock.now()).await?;
            self.metrics.record_published("sent");
        }
        Ok(())
    }
}
