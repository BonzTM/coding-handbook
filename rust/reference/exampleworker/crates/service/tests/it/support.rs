//! Builders and faulty adapters shared by the test modules.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use exampleworker::{
    Metrics,
    messaging::{
        Broker, BrokerError, Consumer, DeadLetters, MemoryBroker, MemoryDeadLetters,
        MemoryProjection, Message,
    },
};
use exampleworker_core::{
    Applied, ApplyError, Backoff, Clock, Projection, StorageError, WidgetEvent, WidgetKey,
};
use jiff::Timestamp;

#[derive(Debug)]
pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        Timestamp::UNIX_EPOCH
    }
}

pub(crate) fn created(id: &str, name: &str) -> Message {
    let body = format!(
        r#"{{"id":"{id}","type":"widget.created","tenant_id":"t1","widget_id":"w1","name":"{name}"}}"#
    );
    Message {
        body,
        headers: HashMap::new(),
    }
}

pub(crate) fn widget() -> WidgetKey {
    WidgetKey::parse("t1", "w1").unwrap()
}

/// Projection that fails a number of times before it works.
#[derive(Debug, Clone, Default)]
pub(crate) struct FlakyProjection {
    pub(crate) inner: MemoryProjection,
    pub(crate) failures: Arc<AtomicU32>,
    pub(crate) attempts: Arc<AtomicU32>,
}

impl FlakyProjection {
    pub(crate) fn failing(times: u32) -> Self {
        Self {
            failures: Arc::new(AtomicU32::new(times)),
            ..Self::default()
        }
    }
}

impl Projection for FlakyProjection {
    async fn apply(&self, event: &WidgetEvent, at: Timestamp) -> Result<Applied, ApplyError> {
        self.attempts.fetch_add(1, Ordering::Relaxed);
        let remaining = self.failures.load(Ordering::Relaxed);
        if remaining > 0 {
            self.failures.store(remaining - 1, Ordering::Relaxed);
            return Err(StorageError("connection reset".into()).into());
        }
        self.inner.apply(event, at).await
    }
}

/// Everything a consumer test needs to inspect.
pub(crate) struct Fixture {
    pub(crate) broker: MemoryBroker,
    pub(crate) projection: FlakyProjection,
    pub(crate) letters: MemoryDeadLetters,
    pub(crate) metrics: Metrics,
}

impl Fixture {
    pub(crate) async fn new(failures: u32, messages: impl IntoIterator<Item = Message>) -> Self {
        let broker = MemoryBroker::default();
        for message in messages {
            broker.publish(message).await.unwrap();
        }
        Self {
            broker,
            projection: FlakyProjection::failing(failures),
            letters: MemoryDeadLetters::default(),
            metrics: Metrics::default(),
        }
    }

    pub(crate) fn consumer(&self) -> Consumer<MemoryBroker, FlakyProjection, MemoryDeadLetters> {
        self.consumer_with(self.projection.clone(), self.letters.clone())
    }

    pub(crate) fn consumer_with<P: Projection, D: DeadLetters>(
        &self,
        projection: P,
        dead_letters: D,
    ) -> Consumer<MemoryBroker, P, D> {
        Consumer {
            broker: self.broker.clone(),
            projection,
            dead_letters,
            clock: Arc::new(FixedClock),
            metrics: self.metrics.clone(),
            backoff: Backoff::new(Duration::from_secs(1), Duration::from_secs(10)),
        }
    }
}

/// Broker that refuses to publish after a number of messages.
#[derive(Debug, Clone)]
pub(crate) struct FullBroker {
    pub(crate) inner: MemoryBroker,
    pub(crate) capacity: usize,
}

impl Broker for FullBroker {
    type Delivery = <MemoryBroker as Broker>::Delivery;

    async fn receive(&self) -> Result<Self::Delivery, BrokerError> {
        self.inner.receive().await
    }

    async fn publish(&self, message: Message) -> Result<(), BrokerError> {
        if self.inner.depth() >= self.capacity {
            return Err(BrokerError("queue is full".into()));
        }
        self.inner.publish(message).await
    }
}
