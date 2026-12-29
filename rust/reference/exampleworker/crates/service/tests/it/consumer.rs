//! Deduplication, retries, dead letters, and stopping.
//!
//! Time is paused, so backoff waits finish at once and in order.

use std::{sync::atomic::Ordering, time::Duration};

use exampleworker::messaging::{DeadLetter, DeadLetters, MemoryProjection};
use exampleworker_core::{
    Applied, ApplyError, InvalidEvent, Projection, StorageError, WidgetEvent,
};
use jiff::Timestamp;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::support::{Fixture, created, widget};

const LONG_ENOUGH: Duration = Duration::from_mins(5);

/// Runs the consumer until it is idle, then stops it.
async fn consume(fixture: &Fixture) {
    let consumer = fixture.consumer();
    let running = consumer.run(CancellationToken::new());
    assert!(
        timeout(LONG_ENOUGH, running).await.is_err(),
        "the loop must keep running"
    );
}

#[tokio::test(start_paused = true)]
async fn redelivered_event_is_applied_once() {
    let event = created("e1", "One");
    let fixture = Fixture::new(0, [event.clone(), created("e2", "Two"), event]).await;
    consume(&fixture).await;

    // Applying e1 again would have restored the old name.
    assert_eq!(
        fixture.projection.inner.name(&widget()).as_deref(),
        Some("Two")
    );
    assert_eq!(fixture.broker.depth(), 0);
    let metrics = fixture.metrics.encode().unwrap();
    assert!(
        metrics.contains(r#"events_consumed_total{outcome="duplicate"} 1"#),
        "{metrics}"
    );
}

#[tokio::test(start_paused = true)]
async fn storage_outage_delays_events_and_keeps_their_order() {
    let failures = 20;
    let fixture = Fixture::new(failures, [created("e1", "One"), created("e2", "Two")]).await;
    consume(&fixture).await;

    let attempts = fixture.projection.attempts.load(Ordering::Relaxed);
    assert_eq!(attempts, failures + 2);
    assert_eq!(
        fixture.projection.inner.name(&widget()).as_deref(),
        Some("Two")
    );
    assert!(fixture.letters.letters().is_empty());
}

/// Projection whose rules do not allow the event `e1`.
#[derive(Debug, Default)]
struct StrictProjection(MemoryProjection);

impl Projection for StrictProjection {
    async fn apply(&self, event: &WidgetEvent, at: Timestamp) -> Result<Applied, ApplyError> {
        if event.id.as_str() == "e1" {
            return Err(InvalidEvent::new("widget is archived").into());
        }
        self.0.apply(event, at).await
    }
}

#[tokio::test(start_paused = true)]
async fn rejected_event_is_parked_and_later_events_continue() {
    let rejected = created("e1", "One");
    let fixture = Fixture::new(0, [rejected.clone(), created("e2", "Two")]).await;
    let projection = StrictProjection::default();
    let applied = projection.0.clone();
    let consumer = fixture.consumer_with(projection, fixture.letters.clone());
    let running = consumer.run(CancellationToken::new());
    assert!(timeout(LONG_ENOUGH, running).await.is_err());

    let [letter] = &fixture.letters.letters()[..] else {
        panic!("one event must be parked");
    };
    assert_eq!(letter.message, rejected);
    assert!(letter.reason.contains("widget is archived"));
    assert_eq!(applied.name(&widget()).as_deref(), Some("Two"));
}

#[tokio::test(start_paused = true)]
async fn invalid_event_is_parked_without_retries() {
    let fixture = Fixture::new(0, [created("e1", "")]).await;
    consume(&fixture).await;

    assert_eq!(fixture.letters.letters().len(), 1);
    assert_eq!(fixture.projection.attempts.load(Ordering::Relaxed), 0);
    assert_eq!(fixture.broker.depth(), 0);
}

#[tokio::test(start_paused = true)]
async fn stopping_during_backoff_returns_the_event_to_the_queue() {
    let fixture = Fixture::new(u32::MAX, [created("e1", "One")]).await;
    let stop = CancellationToken::new();
    let consumer = fixture.consumer();
    let (ended, ()) = tokio::join!(consumer.run(stop.clone()), async {
        while fixture.projection.attempts.load(Ordering::Relaxed) == 0 {
            tokio::task::yield_now().await;
        }
        stop.cancel();
    });

    ended.unwrap();
    assert_eq!(fixture.broker.depth(), 1);
    assert!(fixture.letters.letters().is_empty());
}

#[derive(Debug)]
struct BrokenDeadLetters;

impl DeadLetters for BrokenDeadLetters {
    async fn park(&self, _: DeadLetter) -> Result<(), StorageError> {
        Err(StorageError("disk full".into()))
    }
}

#[tokio::test(start_paused = true)]
async fn event_that_cannot_be_parked_is_not_lost() {
    let fixture = Fixture::new(0, [created("e1", "")]).await;
    let consumer = fixture.consumer_with(fixture.projection.clone(), BrokenDeadLetters);
    let running = consumer.run(CancellationToken::new());
    assert!(timeout(LONG_ENOUGH, running).await.is_err());
    // The cancelled loop dropped its delivery, which returned it to the queue.
    assert_eq!(fixture.broker.depth(), 1);
}

#[derive(Debug)]
struct PanickingProjection;

impl Projection for PanickingProjection {
    async fn apply(&self, _: &WidgetEvent, _: Timestamp) -> Result<Applied, ApplyError> {
        panic!("projection bug");
    }
}

#[tokio::test]
async fn panic_ends_the_task_and_keeps_the_event() {
    let fixture = Fixture::new(0, [created("e1", "One")]).await;
    let consumer = fixture.consumer_with(PanickingProjection, fixture.letters.clone());
    let task = tokio::spawn(async move { consumer.run(CancellationToken::new()).await });
    assert!(task.await.unwrap_err().is_panic());
    assert_eq!(fixture.broker.depth(), 1);
}
