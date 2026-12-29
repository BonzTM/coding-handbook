//! Outbox order, refusals, and broker outages.

use std::{
    num::NonZeroU32,
    sync::{Arc, Mutex},
    time::Duration,
};

use exampleworker::{
    Metrics,
    messaging::{Message, Outbox, OutboxBatch, OutboxMessage, Relay, StoreError},
};
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

use crate::{
    fakes::{FakeBroker, lock},
    meters::Meters,
};

#[derive(Debug, Default)]
struct Rows {
    waiting: Vec<(OutboxMessage, u32)>,
    parked: Vec<String>,
    reasons: Vec<String>,
}

/// Outbox whose batches change it only on commit.
#[derive(Debug, Clone, Default)]
struct FakeOutbox(Arc<Mutex<Rows>>);

struct FakeBatch {
    outbox: FakeOutbox,
    messages: Vec<OutboxMessage>,
    sent: Vec<String>,
    refused: Option<(String, String)>,
}

impl Outbox for FakeOutbox {
    type Batch = FakeBatch;

    async fn lock(&self, limit: NonZeroU32) -> Result<Option<FakeBatch>, StoreError> {
        let limit = usize::try_from(limit.get()).unwrap();
        let rows = lock(&self.0);
        let first = rows.waiting.iter().take(limit);
        Ok(Some(FakeBatch {
            messages: first.map(|(message, _)| message.clone()).collect(),
            outbox: self.clone(),
            sent: Vec::new(),
            refused: None,
        }))
    }

    async fn age(&self) -> Result<Duration, StoreError> {
        Ok(Duration::ZERO)
    }
}

impl OutboxBatch for FakeBatch {
    fn take(&mut self) -> Vec<OutboxMessage> {
        std::mem::take(&mut self.messages)
    }

    async fn sent(&mut self, id: &str) -> Result<(), StoreError> {
        self.sent.push(id.to_owned());
        Ok(())
    }

    async fn refused(&mut self, id: &str, reason: &str) -> Result<bool, StoreError> {
        self.refused = Some((id.to_owned(), reason.to_owned()));
        let rows = lock(&self.outbox.0);
        let row = rows.waiting.iter().find(|(row, _)| row.id == id);
        Ok(row.unwrap().1 == 4)
    }

    async fn commit(self) -> Result<(), StoreError> {
        let mut rows = lock(&self.outbox.0);
        rows.waiting.retain(|(row, _)| !self.sent.contains(&row.id));
        let Some((id, reason)) = self.refused else {
            return Ok(());
        };
        let row = rows.waiting.iter_mut().find(|(row, _)| row.id == id);
        let refusals = &mut row.unwrap().1;
        *refusals += 1;
        if *refusals == 5 {
            rows.waiting.retain(|(row, _)| row.id != id);
            rows.parked.push(id);
            rows.reasons.push(reason);
        }
        Ok(())
    }
}

fn outbox(count: usize) -> FakeOutbox {
    let message = |number: usize| OutboxMessage {
        id: number.to_string(),
        subject: "w1".to_owned(),
        message: Message {
            topic: number.to_string(),
            body: Vec::new(),
        },
    };
    let outbox = FakeOutbox::default();
    lock(&outbox.0).waiting = (0..count).map(|number| (message(number), 0)).collect();
    outbox
}

async fn relay_for(outbox: &FakeOutbox, broker: &FakeBroker, time: Duration) {
    let relay = Relay {
        outbox: outbox.clone(),
        broker: broker.clone(),
        metrics: Metrics::new(&Meters::default().meter()),
        interval: Duration::from_secs(1),
        batch: NonZeroU32::new(10).unwrap(),
    };
    let stop = CancellationToken::new();
    tokio::join!(relay.run(stop.clone()), async {
        sleep(time).await;
        stop.cancel();
    });
}

fn numbers(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|number| number.to_string()).collect()
}

/// One batch per interval would publish 10 of them.
#[tokio::test(start_paused = true)]
async fn a_full_outbox_is_drained_in_order_without_waiting() {
    let (outbox, broker) = (outbox(95), FakeBroker::default());
    relay_for(&outbox, &broker, Duration::from_millis(500)).await;
    assert_eq!(broker.topics(), numbers(0..95));
}

#[tokio::test(start_paused = true)]
async fn a_broker_outage_keeps_every_message_and_the_order() {
    let (outbox, broker) = (outbox(5), FakeBroker::default());
    broker.set_down(true);
    relay_for(&outbox, &broker, Duration::from_hours(1)).await;
    assert_eq!(lock(&outbox.0).waiting.len(), 5);
    assert_eq!(lock(&outbox.0).parked.len(), 0);

    broker.set_down(false);
    relay_for(&outbox, &broker, Duration::from_secs(2)).await;
    assert_eq!(broker.topics(), numbers(0..5));
}

#[tokio::test(start_paused = true)]
async fn a_message_that_is_refused_five_times_is_parked() {
    let (outbox, broker) = (outbox(4), FakeBroker::default());
    broker.refuse("1");
    relay_for(&outbox, &broker, Duration::from_secs(10)).await;
    // The refused message still blocks the ones behind it.
    assert_eq!(broker.topics(), ["0"]);

    relay_for(&outbox, &broker, Duration::from_secs(20)).await;
    assert_eq!(lock(&outbox.0).parked, ["1"]);
    // The operator reads the cause in the dead letter.
    assert_eq!(
        lock(&outbox.0).reasons,
        ["the broker failed: deadline has elapsed"]
    );
    assert_eq!(broker.topics(), ["0", "2", "3"]);
}

/// A limit that also cancels the commit would send the same messages on every
/// scan.
#[tokio::test(start_paused = true)]
async fn a_slow_broker_ends_a_batch_early_and_nothing_is_sent_twice() {
    let (outbox, broker) = (outbox(9), FakeBroker::default());
    broker.set_publish_time(Duration::from_millis(2500));
    relay_for(&outbox, &broker, Duration::from_mins(1)).await;
    assert_eq!(broker.topics(), numbers(0..9));
    assert_eq!(lock(&outbox.0).waiting.len(), 0);
}
