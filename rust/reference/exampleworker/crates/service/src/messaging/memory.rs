//! In-process adapters for tests and local runs. Data is lost on exit.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use exampleworker_core::{
    Applied, ApplyError, EventId, Projection, StorageError, WidgetChange, WidgetEvent, WidgetKey,
};
use jiff::Timestamp;
use tokio::sync::Notify;

use super::{
    broker::{Broker, BrokerError, Delivery, Message},
    consumer::{DeadLetter, DeadLetters},
    outbox::{Outbox, OutboxRecord},
};

// Every critical section below is a few map operations that cannot fail, so
// state left by a panicking thread is still consistent.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Queue with at-least-once delivery.
#[derive(Debug, Clone, Default)]
pub struct MemoryBroker {
    queue: Arc<Queue>,
}

#[derive(Debug, Default)]
struct Queue {
    messages: Mutex<VecDeque<Message>>,
    arrived: Notify,
}

impl MemoryBroker {
    /// Returns the number of messages waiting.
    #[must_use]
    pub fn depth(&self) -> usize {
        lock(&self.queue.messages).len()
    }
}

impl Broker for MemoryBroker {
    type Delivery = MemoryDelivery;

    async fn receive(&self) -> Result<MemoryDelivery, BrokerError> {
        loop {
            // Nothing awaits between the pop and the return, so dropping this
            // future cannot lose a message.
            let next = lock(&self.queue.messages).pop_front();
            if let Some(message) = next {
                return Ok(MemoryDelivery {
                    message,
                    settled: false,
                    queue: Arc::clone(&self.queue),
                });
            }
            self.queue.arrived.notified().await;
        }
    }

    async fn publish(&self, message: Message) -> Result<(), BrokerError> {
        lock(&self.queue.messages).push_back(message);
        self.queue.arrived.notify_one();
        Ok(())
    }
}

/// Message taken from a [`MemoryBroker`].
#[derive(Debug)]
pub struct MemoryDelivery {
    message: Message,
    settled: bool,
    queue: Arc<Queue>,
}

impl Delivery for MemoryDelivery {
    fn message(&self) -> &Message {
        &self.message
    }

    async fn ack(mut self) -> Result<(), BrokerError> {
        self.settled = true;
        Ok(())
    }
}

impl Drop for MemoryDelivery {
    fn drop(&mut self) {
        if !self.settled {
            lock(&self.queue.messages).push_front(self.message.clone());
            self.queue.arrived.notify_one();
        }
    }
}

/// Widget names by key, with the ids of the events that produced them.
#[derive(Debug, Clone, Default)]
pub struct MemoryProjection {
    state: Arc<Mutex<ProjectionState>>,
}

#[derive(Debug, Default)]
struct ProjectionState {
    seen: HashSet<EventId>,
    names: HashMap<WidgetKey, String>,
}

impl MemoryProjection {
    /// Returns the current name of a widget.
    #[must_use]
    pub fn name(&self, key: &WidgetKey) -> Option<String> {
        lock(&self.state).names.get(key).cloned()
    }
}

impl Projection for MemoryProjection {
    async fn apply(&self, event: &WidgetEvent, _: Timestamp) -> Result<Applied, ApplyError> {
        let mut state = lock(&self.state);
        if !state.seen.insert(event.id.clone()) {
            return Ok(Applied::Duplicate);
        }
        match &event.change {
            WidgetChange::Created { name } => {
                state.names.insert(event.key.clone(), name.clone());
            }
            WidgetChange::Deleted => {
                state.names.remove(&event.key);
            }
        }
        Ok(Applied::New)
    }
}

/// Parked events.
#[derive(Debug, Clone, Default)]
pub struct MemoryDeadLetters {
    letters: Arc<Mutex<Vec<DeadLetter>>>,
}

impl MemoryDeadLetters {
    /// Returns the parked events, oldest first.
    #[must_use]
    pub fn letters(&self) -> Vec<DeadLetter> {
        lock(&self.letters).clone()
    }
}

impl DeadLetters for MemoryDeadLetters {
    async fn park(&self, letter: DeadLetter) -> Result<(), StorageError> {
        lock(&self.letters).push(letter);
        Ok(())
    }
}

/// Unsent records in insertion order.
#[derive(Debug, Clone, Default)]
pub struct MemoryOutbox {
    pending: Arc<Mutex<VecDeque<OutboxRecord>>>,
}

impl MemoryOutbox {
    /// Builds an outbox that holds the given records.
    #[must_use]
    pub fn new(records: impl IntoIterator<Item = OutboxRecord>) -> Self {
        Self {
            pending: Arc::new(Mutex::new(records.into_iter().collect())),
        }
    }
}

impl Outbox for MemoryOutbox {
    async fn pending(&self, limit: usize) -> Result<Vec<OutboxRecord>, StorageError> {
        Ok(lock(&self.pending).iter().take(limit).cloned().collect())
    }

    async fn mark_sent(&self, id: &str, _: Timestamp) -> Result<(), StorageError> {
        lock(&self.pending).retain(|record| record.id != id);
        Ok(())
    }
}
