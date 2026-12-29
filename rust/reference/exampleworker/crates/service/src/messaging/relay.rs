//! The transactional outbox and the relay that publishes it.

use std::{error::Error, num::NonZeroU32, time::Duration};

use tokio::time::{Instant, MissedTickBehavior, error::Elapsed, interval, timeout};
use tokio_util::sync::CancellationToken;
use tracing::{error, warn};

use super::{
    broker::{Broker, BrokerError, Message, chain},
    store::StoreError,
};
use crate::metrics::Metrics;

/// Time after which a batch sends nothing more and commits. A limit that also
/// cancelled the commit would send the same messages again on every scan.
const BATCH_TIME: Duration = Duration::from_secs(10);
/// Limit of one publish, and of the question to the broker after it.
const CALL_LIMIT: Duration = Duration::from_secs(3);
/// Longest time that a batch waits for the broker between two statements.
pub(crate) const BROKER_LIMIT: Duration = CALL_LIMIT.saturating_mul(2);
/// Ends a batch when storage hangs. It leaves enough time for the last call and
/// the commit.
const STUCK_LIMIT: Duration = Duration::from_secs(30);

/// An event that was stored in the transaction of the change it describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxMessage {
    /// Event id, which the broker uses to drop a second publish.
    pub id: String,
    /// Entity that the event is about, for the log.
    pub subject: String,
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
    /// The batch was full, or its time was over. More can wait.
    More,
    /// The outbox is empty, locked, or blocked by its first message.
    Done,
}

#[derive(Debug, thiserror::Error)]
enum RelayError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("storage did not answer in time")]
    Stuck(#[from] Elapsed),
}

impl<O: Outbox, B: Broker> Relay<O, B> {
    /// Publishes messages until `stop` is cancelled. The rest goes out after
    /// the next start, or from another replica.
    pub async fn run(&self, stop: CancellationToken) {
        let mut ticks = interval(self.interval);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        while stop.run_until_cancelled(ticks.tick()).await.is_some() {
            while !stop.is_cancelled() && matches!(self.scan(&stop).await, Progress::More) {}
        }
    }

    async fn scan(&self, stop: &CancellationToken) -> Progress {
        let published = timeout(STUCK_LIMIT, self.publish_batch(stop)).await;
        match published.map_err(RelayError::from).flatten() {
            Ok(progress) => progress,
            Err(error) => {
                error!(
                    error_type = "storage",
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
    async fn publish_batch(&self, stop: &CancellationToken) -> Result<Progress, RelayError> {
        let end = Instant::now() + BATCH_TIME;
        let Some(mut batch) = self.outbox.lock(self.batch).await? else {
            return Ok(Progress::Done);
        };
        let messages = batch.take();
        let mut progress = if messages.len() < self.batch.get() as usize {
            Progress::Done
        } else {
            Progress::More
        };
        for next in messages {
            if Instant::now() >= end || stop.is_cancelled() {
                progress = Progress::More;
                break;
            }
            if !self.settle(&mut batch, &next).await? {
                progress = Progress::Done;
                break;
            }
        }
        batch.commit().await?;
        Ok(progress)
    }

    /// Publishes one message and marks the result. Returns whether the relay can
    /// go on with the next message.
    async fn settle(&self, batch: &mut O::Batch, next: &OutboxMessage) -> Result<bool, StoreError> {
        let (id, message) = (next.id.as_str(), &next.message);
        let published = within(self.broker.publish(id, message)).await;
        let Err(failure) = published else {
            batch.sent(id).await?;
            self.metrics.record_published(&message.topic, "sent");
            return Ok(true);
        };
        // The error does not show whether the broker is down. A message that the
        // broker drops without an answer would otherwise block the outbox for ever.
        let refused = within(self.broker.check()).await.is_ok();
        let parked = refused && batch.refused(id, &chain(&failure)).await?;
        let outcome = match (refused, parked) {
            (_, true) => "parked",
            (true, false) => "refused",
            (false, false) => "failed",
        };
        warn!(
            error_type = "broker",
            error = &failure as &dyn Error,
            event_id = id,
            event_type = message.topic,
            event_subject = next.subject,
            outcome,
            "publish failed"
        );
        self.metrics.record_published(&message.topic, outcome);
        Ok(parked)
    }
}

/// Bounds a call to the broker while a transaction waits for it.
pub(crate) async fn within<T>(
    call: impl Future<Output = Result<T, BrokerError>>,
) -> Result<T, BrokerError> {
    let answer = timeout(CALL_LIMIT, call).await;
    answer.unwrap_or_else(|slow| Err(BrokerError(slow.into())))
}
