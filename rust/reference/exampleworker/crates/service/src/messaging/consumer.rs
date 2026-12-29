//! The consume loop: count, apply, retry, park, and pause in an outage.

use std::{
    error::Error,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use exampleworker_core::{Backoff, EventKey, WidgetEvent};
use tokio::time::{Instant, sleep, timeout};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};
use tracing::{Instrument, Span, error, field, info, info_span, warn};

use super::{
    broker::{Broker, Delivery, chain},
    envelope,
    store::{Applied, ApplyError, Attempt, DeadLetter, EventStore, FailureClass},
};
use crate::{
    metrics::Metrics,
    telemetry::{self, AUDIT_TARGET},
};

const MAX_ATTEMPTS: u32 = 5;
/// Limit of one attempt. It is shorter than the shutdown grace period, so a
/// stop never interrupts an attempt.
pub(crate) const ATTEMPT_LIMIT: Duration = Duration::from_secs(10);
/// Limit of each short call to storage around an attempt.
const STORE_LIMIT: Duration = Duration::from_secs(3);
/// Waits between attempts, and between checks in an outage.
const WAITS: Backoff = Backoff::new(Duration::from_secs(1), 4, Duration::from_mins(1));

/// Whether this process can handle messages.
#[derive(Debug, Clone, Default)]
pub struct Health(Arc<AtomicBool>);

impl Health {
    /// Returns `false` until storage has answered, and in an outage.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    fn set(&self, ready: bool) {
        self.0.store(ready, Ordering::Relaxed);
    }
}

/// Consumes events one at a time.
///
/// Events of one widget must not run at the same time. Another replica can
/// still reorder them, and so can a delayed retry. The version of the event
/// decides then.
#[derive(Debug)]
pub struct Consumer<B, S> {
    /// Source of events.
    pub broker: B,
    /// The consumer's own database.
    pub store: Arc<S>,
    /// Outcome counters.
    pub metrics: Metrics,
    /// Tells the readiness probe about an outage.
    pub health: Health,
}

/// What the loop does next.
enum Flow {
    Continue,
    /// Storage is down. The attempt of this event must not count.
    Outage(Option<EventKey>),
}

/// Outcome for the metric, and what the loop does next.
type Handled = (&'static str, Flow);

/// Why an attempt did not apply the event.
enum Failure {
    Rejected(String),
    Retry(String),
}

impl<B: Broker, S: EventStore> Consumer<B, S> {
    /// Consumes events until `stop` is cancelled. The event being handled then
    /// finishes first.
    pub async fn run(&self, stop: CancellationToken) {
        let mut failures: u32 = 0;
        self.wait_for_store(None, &stop).await;
        while let Some(received) = stop.run_until_cancelled(self.broker.receive()).await {
            match received {
                Ok(delivery) => {
                    failures = 0;
                    if let Flow::Outage(interrupted) = self.observe(delivery).await {
                        self.wait_for_store(interrupted, &stop).await;
                    }
                }
                Err(error) => {
                    failures = failures.saturating_add(1);
                    error!(
                        error_type = "broker",
                        error = &error as &dyn Error,
                        failures,
                        "receive failed"
                    );
                    pause(failures, &stop).await;
                }
            }
        }
    }

    async fn observe(&self, delivery: B::Delivery) -> Flow {
        let started = Instant::now();
        let topic = delivery.message().topic.clone();
        let span = info_span!(
            "process_event",
            otel.name = format!("process {topic}"),
            otel.kind = "consumer",
            messaging.message.id = field::Empty,
            event_id = field::Empty,
            event_type = topic,
            event_subject = field::Empty,
            trace_id = field::Empty,
            span_id = field::Empty,
        );
        let (outcome, flow) = self.handle(delivery).instrument(span).await;
        self.metrics
            .record_processed(&topic, outcome, started.elapsed());
        flow
    }

    async fn handle(&self, delivery: B::Delivery) -> Handled {
        let (event, traceparent) = match envelope::decode(&delivery.message().body) {
            Ok(decoded) => decoded,
            Err(invalid) => {
                let class = FailureClass::Invalid;
                return self.park(delivery, None, class, invalid.to_string()).await;
            }
        };
        let span = Span::current();
        span.record("messaging.message.id", event.key.id());
        span.record("event_id", event.key.id());
        span.record("event_subject", event.widget.widget());
        telemetry::continue_trace(&span, traceparent.as_deref());

        match timeout(STORE_LIMIT, self.store.begin_attempt(&event.key)).await {
            Ok(Ok(Attempt::AlreadySettled)) => self.settle(delivery, "duplicate").await,
            Ok(Ok(Attempt::Number(attempt))) if attempt > MAX_ATTEMPTS => {
                let reason = "the process ended in every attempt".to_owned();
                let class = FailureClass::Exhausted;
                self.park(delivery, Some(event.key), class, reason).await
            }
            Ok(Ok(Attempt::Number(attempt))) => self.process(delivery, event, attempt).await,
            Ok(Err(error)) => self.bookkeeping_failed(delivery, &error).await,
            Err(slow) => self.bookkeeping_failed(delivery, &slow).await,
        }
    }

    async fn process(&self, delivery: B::Delivery, event: WidgetEvent, attempt: u32) -> Handled {
        match self.attempt(&event).await {
            Ok(Applied::Processed) => {
                audit(&event, "success");
                self.settle(delivery, "processed").await
            }
            Ok(Applied::Outdated) => self.settle(delivery, "processed").await,
            Ok(Applied::Duplicate) => self.settle(delivery, "duplicate").await,
            Err(Failure::Rejected(reason)) => {
                let class = FailureClass::Permanent;
                self.park(delivery, Some(event.key), class, reason).await
            }
            Err(Failure::Retry(reason)) => {
                self.attempt_failed(delivery, event.key, attempt, reason)
                    .await
            }
        }
    }

    /// Applies the event in a task of its own, so a panic is a failed attempt
    /// and not the end of the process.
    async fn attempt(&self, event: &WidgetEvent) -> Result<Applied, Failure> {
        let (store, own) = (Arc::clone(&self.store), event.clone());
        let work = async move { store.apply(&own).await }.in_current_span();
        match timeout(ATTEMPT_LIMIT, AbortOnDropHandle::new(tokio::spawn(work))).await {
            Ok(Ok(Ok(applied))) => Ok(applied),
            Ok(Ok(Err(ApplyError::Rejected(rule)))) => Err(Failure::Rejected(rule.to_string())),
            Ok(Ok(Err(ApplyError::Store(error)))) => Err(Failure::Retry(chain(&error))),
            // The error holds the message of the panic, which can quote data.
            Ok(Err(_)) => Err(Failure::Retry("the attempt panicked".to_owned())),
            Err(_) => {
                // The commit may have happened. A redelivery is then a duplicate,
                // and leaves no other record of the change.
                audit(event, "unknown");
                Err(Failure::Retry("the attempt exceeded 10 s".to_owned()))
            }
        }
    }

    /// Decides what a failed attempt means. The error does not show whether
    /// storage is down or refuses this event. A check of storage does.
    async fn attempt_failed(
        &self,
        delivery: B::Delivery,
        key: EventKey,
        attempt: u32,
        reason: String,
    ) -> Handled {
        if !self.store_answers().await {
            self.give_back(delivery, Duration::ZERO).await;
            return ("returned", Flow::Outage(Some(key)));
        }
        if attempt == MAX_ATTEMPTS {
            let class = FailureClass::Exhausted;
            return self.park(delivery, Some(key), class, reason).await;
        }
        let delay = WAITS.delay(attempt, rand::random());
        warn!(
            error_type = "attempt",
            error_message = reason,
            attempt,
            ?delay,
            "attempt failed; will retry"
        );
        self.give_back(delivery, delay).await;
        ("retry", Flow::Continue)
    }

    /// Returns a message whose attempt or dead letter could not be written.
    async fn bookkeeping_failed(
        &self,
        delivery: B::Delivery,
        error: &(dyn Error + Send + Sync + 'static),
    ) -> Handled {
        let answers = self.store_answers().await;
        warn!(
            error_type = "storage",
            error = error as &dyn Error,
            answers,
            "storage refused the bookkeeping"
        );
        if answers {
            // Only this message has a problem, so only this message waits.
            self.give_back(delivery, WAITS.ceiling(MAX_ATTEMPTS)).await;
            return ("retry", Flow::Continue);
        }
        self.give_back(delivery, Duration::ZERO).await;
        ("returned", Flow::Outage(None))
    }

    /// Stores a dead letter. The message is acknowledged only after that.
    async fn park(
        &self,
        delivery: B::Delivery,
        key: Option<EventKey>,
        class: FailureClass,
        reason: String,
    ) -> Handled {
        let letter = DeadLetter {
            message: delivery.message().clone(),
            key,
            class,
            reason,
        };
        match timeout(STORE_LIMIT, self.store.park(&letter)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return self.bookkeeping_failed(delivery, &error).await,
            Err(slow) => return self.bookkeeping_failed(delivery, &slow).await,
        }
        let class = class.as_str();
        error!(
            error_type = class,
            error_message = letter.reason,
            "event parked"
        );
        self.settle(delivery, class).await
    }

    /// Acknowledges. A failure only leads to a redelivery, which the inbox
    /// recognizes.
    async fn settle(&self, delivery: B::Delivery, outcome: &'static str) -> Handled {
        if let Err(error) = delivery.ack().await {
            self.metrics.record_ack_failure();
            warn!(
                error_type = "broker",
                error = &error as &dyn Error,
                "acknowledge failed"
            );
        }
        (outcome, Flow::Continue)
    }

    /// Returns the message. If that fails, the broker delivers it again after
    /// its own timeout.
    async fn give_back(&self, delivery: B::Delivery, delay: Duration) {
        if let Err(error) = delivery.give_back(delay).await {
            warn!(
                error_type = "broker",
                error = &error as &dyn Error,
                "return failed"
            );
        }
    }

    async fn store_answers(&self) -> bool {
        matches!(timeout(STORE_LIMIT, self.store.check()).await, Ok(Ok(())))
    }

    /// Pauses until storage answers. An outage is not a fault of a message, so
    /// the number of checks has no limit.
    async fn wait_for_store(&self, interrupted: Option<EventKey>, stop: &CancellationToken) {
        let mut checks: u32 = 0;
        while !self.recovered(interrupted.as_ref()).await {
            if checks == 0 {
                self.health.set(false);
                self.metrics.set_paused(true);
                error!(
                    error_type = "storage",
                    "storage does not answer; consumption pauses"
                );
            }
            checks = checks.saturating_add(1);
            if !pause(checks, stop).await {
                return;
            }
        }
        if checks > 0 {
            info!(checks, "storage answers; consumption resumes");
        }
        self.metrics.set_paused(false);
        self.health.set(true);
    }

    async fn recovered(&self, interrupted: Option<&EventKey>) -> bool {
        let Some(key) = interrupted else {
            return self.store_answers().await;
        };
        let taken_back = timeout(STORE_LIMIT, self.store.take_back_attempt(key)).await;
        matches!(taken_back, Ok(Ok(())))
    }
}

/// Writes the audit record of a change. The event does not name a person, so its
/// producer is the actor.
fn audit(event: &WidgetEvent, result: &'static str) {
    let producer = event.key.source();
    info!(
        target: AUDIT_TARGET,
        source = producer,
        actor = producer,
        tenant = event.widget.tenant(),
        action = "catalog.update",
        resource = format!("catalog/{}", event.widget.widget()),
        result,
        "audit event"
    );
}

/// Waits before the next attempt or check. Returns `false` when stopped first.
async fn pause(attempt: u32, stop: &CancellationToken) -> bool {
    let delay = WAITS.delay(attempt, rand::random());
    stop.run_until_cancelled(sleep(delay)).await.is_some()
}
