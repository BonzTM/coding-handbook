//! The transactional outbox and the relay that publishes it.

use std::{error::Error, num::NonZeroU32, time::Duration};

use tokio::time::{MissedTickBehavior, error::Elapsed, interval, timeout};
use tokio_util::sync::CancellationToken;
use tracing::{error, warn};

use super::{
    broker::{Broker, Message, PublishError},
    store::StoreError,
};
use crate::metrics::Metrics;

/// Limit of one batch. The batch holds the relay's lock, and no request waits
/// for that lock.
const BATCH_LIMIT: Duration = Duration::from_secs(10);

/// An event that was stored in the transaction of the change it describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxMessage {
    /// Event id, which the broker uses to drop a second publish.
    pub id: String,
    /// Message to publish.
    pub message: Message,
}

/// Events waiting to be published.
pub trait Outbox: Send + Sync + 'static {
    /// A locked group of messages.
    type Batch: OutboxBatch;

    /// Locks up to `limit` messages in the order of their changes.
    ///
    /// Returns `None` while another relay has the lock. Two relays at once
    /// could publish a later event of a widget first.
    fn lock(
        &self,
        limit: NonZeroU32,
    ) -> impl Future<Output = Result<Option<Self::Batch>, StoreError>> + Send;

    /// Returns the age of the oldest message that waits.
    fn age(&self) -> impl Future<Output = Result<Duration, StoreError>> + Send;
}

/// Messages that only this relay can publish. Dropping the batch keeps them.
pub trait OutboxBatch: Send {
    /// Takes the messages, oldest first.
    fn take(&mut self) -> Vec<OutboxMessage>;

    /// Marks a message as published.
    fn sent(&mut self, id: &str) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Counts a refusal by the broker. The fifth one parks the message, and
    /// then this returns `true`.
    fn refused(
        &mut self,
        id: &str,
        reason: &str,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// Makes the marks durable.
    fn commit(self) -> impl Future<Output = Result<(), StoreError>> + Send;
}

/// Publishes outbox messages in order.
#[derive(Debug)]
pub struct Relay<O, B> {
    /// Messages to publish.
    pub outbox: O,
    /// Destination.
    pub broker: B,
    /// Outcome counters.
    pub metrics: Metrics,
    /// Time between scans of an empty outbox.
    pub interval: Duration,
    /// Largest number of messages per batch.
    pub batch: NonZeroU32,
}

/// How a batch ended.
enum Progress {
    /// Every message of a full batch is settled. More can wait.
    Full,
    /// The outbox is empty, locked, or blocked by its first message.
    Done,
}

#[derive(Debug, thiserror::Error)]
enum RelayError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the batch exceeded its time limit")]
    Slow(#[from] Elapsed),
}

impl<O: Outbox, B: Broker> Relay<O, B> {
    /// Publishes messages until `stop` is cancelled. The rest goes out after
    /// the next start, or from another replica.
    pub async fn run(&self, stop: CancellationToken) {
        let mut ticks = interval(self.interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        while stop.run_until_cancelled(ticks.tick()).await.is_some() {
            while !stop.is_cancelled() && matches!(self.scan().await, Progress::Full) {}
        }
    }

    async fn scan(&self) -> Progress {
        let published = timeout(BATCH_LIMIT, self.publish_batch()).await;
        match published.map_err(RelayError::from).flatten() {
            Ok(progress) => progress,
            Err(error) => {
                error!(
                    error = &error as &dyn Error,
                    "outbox scan failed; will retry"
                );
                Progress::Done
            }
        }
    }

    /// Stops at the first message that is neither sent nor parked, so a later
    /// message never overtakes it. A crash before the commit publishes the
    /// batch again. Consumers detect that by the event id.
    async fn publish_batch(&self) -> Result<Progress, RelayError> {
        let Some(mut batch) = self.outbox.lock(self.batch).await? else {
            return Ok(Progress::Done);
        };
        let messages = batch.take();
        let mut progress = if messages.len() < self.batch.get() as usize {
            Progress::Done
        } else {
            Progress::Full
        };
        for OutboxMessage { id, message } in messages {
            let settled = match self.broker.publish(&id, &message).await {
                Ok(()) => {
                    batch.sent(&id).await?;
                    self.metrics.record_published("sent");
                    true
                }
                Err(error) => self.settle_failure(&mut batch, &id, &error).await?,
            };
            if !settled {
                progress = Progress::Done;
                break;
            }
        }
        batch.commit().await?;
        Ok(progress)
    }

    /// Returns whether the relay can go on with the next message.
    async fn settle_failure(
        &self,
        batch: &mut O::Batch,
        id: &str,
        failure: &PublishError,
    ) -> Result<bool, StoreError> {
        warn!(
            error = failure as &dyn Error,
            event_id = id,
            "publish failed"
        );
        let parked = match failure {
            PublishError::Refused(source) => batch.refused(id, &source.to_string()).await?,
            PublishError::Unavailable(_) => false,
        };
        let outcome = if parked { "parked" } else { "failed" };
        self.metrics.record_published(outcome);
        Ok(parked)
    }
}
