//! Behavior while the consumer's own storage is down.

use std::{sync::atomic::Ordering::SeqCst, time::Duration};

use exampleworker_core::EventKey;
use tokio::time::sleep;

use crate::fakes::{Fault, Fixture, created, lock};

const HOUR: Duration = Duration::from_hours(1);
const NONE: [&str; 0] = [];

#[tokio::test(start_paused = true)]
async fn a_long_outage_parks_nothing_and_every_event_is_processed() {
    let fixture = Fixture::default();
    fixture.store.down.store(true, SeqCst);
    let story = async {
        for number in 0..20 {
            let widget = format!("w{number}");
            fixture.broker.send(created(&widget, &widget, 1, "One"));
        }
        sleep(HOUR * 2).await;
        assert!(!fixture.health.is_ready());
        let paused = || fixture.meters.read("catalog.consumer.paused", &[]);
        assert_eq!(paused(), [": 1"]);
        assert_eq!(fixture.broker.depth(), 20, "messages stay in the broker");
        fixture.store.down.store(false, SeqCst);
        // The longest wait between two checks.
        sleep(Duration::from_secs(61)).await;
        assert!(fixture.health.is_ready());
        assert_eq!(paused(), [": 0"]);
    };
    tokio::join!(fixture.consume_for(HOUR * 3), story);

    assert_eq!(fixture.store.classes(), NONE);
    for number in 0..20 {
        let name = fixture.store.name(&format!("w{number}"));
        assert_eq!(name.as_deref(), Some("One"));
    }
}

/// Storage fails in the middle of an attempt, more often than five times.
#[tokio::test(start_paused = true)]
async fn attempts_that_an_outage_ended_do_not_count() {
    let fixture = Fixture::new([created("e1", "w1", 1, "One")]);
    let key = EventKey::parse("/widgets", "e1").unwrap();
    let hang = || lock(&fixture.store.faults).insert("e1".to_owned(), (Fault::Hangs, 1));
    hang();
    let story = async {
        for _ in 0..8 {
            // Wait until an attempt hangs. Then storage goes away.
            while lock(&fixture.store.faults)["e1"].1 > 0 {
                sleep(Duration::from_millis(100)).await;
            }
            assert_eq!(lock(&fixture.store.state).attempts[&key], 1);
            fixture.store.down.store(true, SeqCst);
            sleep(Duration::from_secs(20)).await;
            hang();
            fixture.store.down.store(false, SeqCst);
        }
    };
    tokio::join!(fixture.consume_for(HOUR), story);
    assert_eq!(fixture.store.classes(), NONE);
    assert_eq!(fixture.store.name("w1").as_deref(), Some("One"));
}
