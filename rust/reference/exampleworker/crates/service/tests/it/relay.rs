//! Outbox ordering, failure, and the final flush.

use std::{num::NonZeroUsize, sync::Arc, time::Duration};

use exampleworker::{
    Metrics,
    messaging::{Broker, Delivery, MemoryBroker, MemoryOutbox, Outbox, OutboxRecord, Relay},
};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use crate::support::{FixedClock, FullBroker};

fn relay(
    outbox: &MemoryOutbox,
    broker: &MemoryBroker,
    capacity: usize,
) -> Relay<MemoryOutbox, FullBroker> {
    Relay {
        outbox: outbox.clone(),
        broker: FullBroker {
            inner: broker.clone(),
            capacity,
        },
        clock: Arc::new(FixedClock),
        metrics: Metrics::default(),
        interval: Duration::from_secs(1),
        batch: NonZeroUsize::new(2).unwrap(),
    }
}

fn records() -> [OutboxRecord; 3] {
    ["a", "b", "c"].map(|id| OutboxRecord::new(id, id))
}

async fn take(broker: &MemoryBroker) -> String {
    let delivery = broker.receive().await.unwrap();
    let body = delivery.message().body.clone();
    delivery.ack().await.unwrap();
    body
}

#[tokio::test(start_paused = true)]
async fn records_are_published_in_order_across_batches() {
    let (outbox, broker) = (MemoryOutbox::new(records()), MemoryBroker::default());
    let relay = relay(&outbox, &broker, usize::MAX);
    let running = relay.run(CancellationToken::new());
    assert!(timeout(Duration::from_secs(5), running).await.is_err());

    assert_eq!(outbox.pending(10).await.unwrap(), []);
    for expected in ["a", "b", "c"] {
        assert_eq!(take(&broker).await, expected);
    }
}

#[tokio::test(start_paused = true)]
async fn failed_publish_keeps_the_record_and_everything_after_it() {
    let (outbox, broker) = (MemoryOutbox::new(records()), MemoryBroker::default());
    let relay = relay(&outbox, &broker, 1);
    let running = relay.run(CancellationToken::new());
    assert!(timeout(Duration::from_secs(5), running).await.is_err());

    let [_, second, third] = records();
    assert_eq!(outbox.pending(10).await.unwrap(), [second, third]);
}

#[tokio::test]
async fn stopping_publishes_what_is_pending() {
    let (outbox, broker) = (MemoryOutbox::new(records()), MemoryBroker::default());
    let stop = CancellationToken::new();
    stop.cancel();
    relay(&outbox, &broker, usize::MAX).run(stop).await.unwrap();
    assert_eq!(broker.depth(), 2, "one batch is flushed");
}
