//! The consume loop: decode, apply, retry, park.

use std::sync::Arc;

use exampleworker_core::{
    Applied, ApplyError, Backoff, Clock, InvalidEvent, Projection, StorageError,
};
use jiff::Timestamp;
use opentelemetry::global;
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;
use tracing::{Instrument, Span, error, field, info, info_span, warn};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use super::{
    broker::{Broker, Delivery, Message},
    wire,
};
use crate::metrics::Metrics;

/// An event that can never succeed. An operator must look at it.
#[derive(Debug, Clone)]
pub struct DeadLetter {
    /// The original message, so it can be replayed.
    pub message: Message,
    /// Why it cannot succeed.
    pub reason: String,
    /// When it was parked.
    pub parked_at: Timestamp,
}

/// Durable storage for parked events.
pub trait DeadLetters: Send + Sync + 'static {
    /// Stores the event. A failed `ack` parks the same event again.
    fn park(&self, letter: DeadLetter) -> impl Future<Output = Result<(), StorageError>> + Send;
}

/// Consumes one stream of events in order.
///
/// Events for one widget must stay in order, so this loop handles one event at
/// a time. To add throughput, add partitions and replicas.
///
/// Storage failures are retried without a limit. Giving up would park every
/// event of a long outage, and replaying them later would break the order.
#[derive(Debug)]
pub struct Consumer<B, P, D> {
    /// Source of events.
    pub broker: B,
    /// State the events change.
    pub projection: P,
    /// Where failed events are parked.
    pub dead_letters: D,
    /// Source of the current instant.
    pub clock: Arc<dyn Clock>,
    /// Outcome counters.
    pub metrics: Metrics,
    /// Wait between attempts.
    pub backoff: Backoff,
}

enum Outcome {
    Settled(&'static str),
    Parked(DeadLetter),
    Stopped,
}

impl<B: Broker, P: Projection, D: DeadLetters> Consumer<B, P, D> {
    /// Consumes events until `stop` is cancelled.
    ///
    /// The event being handled when `stop` is cancelled finishes first, unless
    /// it is waiting to be retried. In that case it returns to the queue.
    ///
    /// # Errors
    ///
    /// Never fails today. The result lets the caller supervise every task the
    /// same way.
    pub async fn run(&self, stop: CancellationToken) -> anyhow::Result<()> {
        let mut failures: u32 = 0;
        while let Some(received) = stop.run_until_cancelled(self.broker.receive()).await {
            match received {
                Ok(delivery) => {
                    failures = 0;
                    let span = message_span(delivery.message());
                    self.handle(delivery, &stop).instrument(span).await;
                }
                Err(error) => {
                    failures = failures.saturating_add(1);
                    error!(
                        error = &error as &dyn std::error::Error,
                        failures, "receive failed"
                    );
                    self.pause(failures, &stop).await;
                }
            }
        }
        Ok(())
    }

    async fn handle(&self, delivery: B::Delivery, stop: &CancellationToken) {
        let outcome = match self.process(delivery.message(), stop).await {
            Outcome::Settled(outcome) => outcome,
            Outcome::Parked(letter) => {
                warn!(reason = letter.reason, "event parked");
                if let Err(error) = self.dead_letters.park(letter).await {
                    // Dropping the delivery returns it to the queue.
                    error!(
                        error = &error as &dyn std::error::Error,
                        "cannot park event"
                    );
                    self.pause(1, stop).await;
                    return;
                }
                "parked"
            }
            Outcome::Stopped => return,
        };
        // A failed ack causes a redelivery, which the projection ignores.
        if let Err(error) = delivery.ack().await {
            warn!(error = &error as &dyn std::error::Error, "ack failed");
        }
        self.metrics.record_consumed(outcome);
    }

    async fn process(&self, message: &Message, stop: &CancellationToken) -> Outcome {
        let event = match wire::decode(&message.body) {
            Ok(event) => event,
            Err(error) => return self.reject(message, &error),
        };
        Span::current().record("messaging.message.id", event.id.as_str());
        let mut attempt: u32 = 1;
        loop {
            let failure = match self.projection.apply(&event, self.clock.now()).await {
                Ok(Applied::New) => {
                    info!(attempt, "event applied");
                    return Outcome::Settled("applied");
                }
                Ok(Applied::Duplicate) => {
                    info!("duplicate event ignored");
                    return Outcome::Settled("duplicate");
                }
                Err(ApplyError::Rejected(error)) => return self.reject(message, &error),
                Err(ApplyError::Storage(failure)) => failure,
            };
            warn!(
                error = &failure as &dyn std::error::Error,
                attempt, "attempt failed; will retry"
            );
            self.metrics.record_retry();
            if !self.pause(attempt, stop).await {
                return Outcome::Stopped;
            }
            attempt = attempt.saturating_add(1);
        }
    }

    fn reject(&self, message: &Message, error: &InvalidEvent) -> Outcome {
        Outcome::Parked(DeadLetter {
            message: message.clone(),
            reason: error.to_string(),
            parked_at: self.clock.now(),
        })
    }

    /// Waits before the next attempt. Returns `false` when stopped first.
    async fn pause(&self, attempt: u32, stop: &CancellationToken) -> bool {
        let delay = self.backoff.delay(attempt, rand::random());
        stop.run_until_cancelled(sleep(delay)).await.is_some()
    }
}

/// Continues the producer's trace when the message carries one.
fn message_span(message: &Message) -> Span {
    let span = info_span!(
        "process_event",
        otel.kind = "consumer",
        messaging.message.id = field::Empty,
    );
    let parent = global::get_text_map_propagator(|propagator| propagator.extract(&message.headers));
    if let Err(error) = span.set_parent(parent) {
        // Expected when no exporter is configured.
        tracing::trace!(?error, "span has no trace context");
    }
    span
}
