//! Attempts, retries, and dead letters.
//!
//! Time is paused, so waits finish at once and in order.

use std::{sync::atomic::Ordering::SeqCst, time::Duration};

use exampleworker_core::EventKey;

use crate::fakes::{Fault, Fixture, created, deleted, lock};

/// Longer than the four waits between five attempts.
const LONG: Duration = Duration::from_mins(10);
const NONE: [&str; 0] = [];

#[tokio::test(start_paused = true)]
async fn a_redelivered_event_is_applied_once() {
    let event = created("e1", "w1", 1, "One");
    let fixture = Fixture::new([event.clone(), event]);
    fixture.consume_for(LONG).await;

    assert_eq!(fixture.store.name("w1").as_deref(), Some("One"));
    assert_eq!(fixture.broker.depth(), 0);
    let outcomes = fixture
        .meters
        .read("catalog.message.processed", &["outcome"]);
    assert_eq!(outcomes, ["duplicate: 1", "processed: 1"]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_attempt_is_repeated() {
    for fault in [Fault::Refuses, Fault::Hangs, Fault::Panics] {
        let fixture = Fixture::new([created("e1", "w1", 1, "One")]).with_fault("e1", fault, 4);
        fixture.consume_for(LONG).await;
        let name = fixture.store.name("w1");
        assert_eq!(name.as_deref(), Some("One"), "{fault:?}");
        assert_eq!(fixture.store.classes(), NONE, "{fault:?}");
    }
}

/// Without a limit, one bad event would stop everything behind it.
#[tokio::test(start_paused = true)]
async fn an_event_that_always_fails_is_parked_and_later_events_continue() {
    for fault in [Fault::Refuses, Fault::Hangs, Fault::Panics] {
        let bad = created("bad", "w1", 1, "One");
        let fixture = Fixture::new([bad.clone(), created("e2", "w2", 1, "Two")]);
        let fixture = fixture.with_fault("bad", fault, u32::MAX);
        fixture.consume_for(LONG).await;

        assert_eq!(fixture.store.classes(), ["exhausted"], "{fault:?}");
        let letter = lock(&fixture.store.state).letters[0].clone();
        assert_eq!(letter.message, bad);
        // The message of a panic can quote data.
        assert!(!letter.reason.contains("store bug"), "{}", letter.reason);
        let key = EventKey::parse("/widgets", "bad").unwrap();
        assert_eq!(lock(&fixture.store.state).attempts[&key], 5);
        assert_eq!(fixture.store.name("w2").as_deref(), Some("Two"));
        assert_eq!(fixture.broker.depth(), 0);
    }
}

/// The process died in every attempt, so nobody parked the event.
#[tokio::test(start_paused = true)]
async fn an_event_that_ended_the_process_five_times_is_parked() {
    let fixture = Fixture::new([created("e1", "w1", 1, "One")]);
    let key = EventKey::parse("/widgets", "e1").unwrap();
    lock(&fixture.store.state).attempts.insert(key, 5);
    fixture.consume_for(LONG).await;
    assert_eq!(fixture.store.classes(), ["exhausted"]);
    assert_eq!(fixture.store.name("w1"), None);
}

#[tokio::test(start_paused = true)]
async fn invalid_and_rejected_events_are_parked_at_once() {
    let mut invalid = created("e1", "w1", 1, "One");
    invalid.body = b"\xff not json".to_vec();
    let fixture = Fixture::new([
        invalid.clone(),
        deleted("e2", "w2", 2),
        created("e3", "w2", 3, "Again"),
    ]);
    fixture.consume_for(Duration::from_millis(1)).await;

    assert_eq!(fixture.store.classes(), ["invalid", "permanent"]);
    assert_eq!(lock(&fixture.store.state).letters[0].message, invalid);
    assert_eq!(fixture.broker.depth(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_message_that_cannot_be_parked_is_kept_and_parked_later() {
    let mut invalid = created("e1", "w1", 1, "One");
    invalid.body.clear();
    let fixture = Fixture::new([invalid, created("e2", "w2", 1, "Two")]);
    fixture.store.broken_parks.store(2, SeqCst);
    fixture.consume_for(Duration::from_secs(30)).await;
    assert_eq!(fixture.store.classes(), NONE);
    assert_eq!(fixture.broker.depth(), 1);
    // Only the message with the problem waits.
    assert_eq!(fixture.store.name("w2").as_deref(), Some("Two"));

    fixture.consume_for(LONG).await;
    assert_eq!(fixture.store.classes(), ["invalid"]);
}

/// The first attempt fails, so the retry arrives after the deletion.
#[tokio::test(start_paused = true)]
async fn a_late_retry_does_not_undo_a_newer_event() {
    let fixture = Fixture::new([created("e1", "w1", 1, "One"), deleted("e2", "w1", 2)]);
    let fixture = fixture.with_fault("e1", Fault::Refuses, 1);
    fixture.consume_for(LONG).await;
    assert_eq!(fixture.store.name("w1"), None);
    assert_eq!(fixture.store.classes(), NONE);
}
