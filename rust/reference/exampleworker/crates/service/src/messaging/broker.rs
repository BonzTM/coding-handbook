//! The broker operations the worker needs.

use std::{collections::HashMap, error::Error};

/// One message as the broker stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Encoded event.
    pub body: String,
    /// Transport metadata, including trace context.
    pub headers: HashMap<String, String>,
}

/// The broker could not complete an operation. Trying again may succeed.
#[derive(Debug, thiserror::Error)]
#[error("broker failed")]
pub struct BrokerError(#[source] pub Box<dyn Error + Send + Sync>);

/// A message the broker has handed to this consumer.
///
/// `ack` takes ownership, so a delivery is settled at most once. An
/// implementation must return the message to the queue when the value is
/// dropped without an `ack`. A panic, a cancelled task, or an early return
/// therefore leads to a redelivery and never to a lost message.
///
/// Many brokers also redeliver a message that is held for too long. The
/// consumer holds a message through a storage outage, so an implementation
/// must keep extending that deadline until the value is dropped.
pub trait Delivery: Send {
    /// Returns the message.
    fn message(&self) -> &Message;

    /// Tells the broker the message is finished.
    fn ack(self) -> impl Future<Output = Result<(), BrokerError>> + Send;
}

/// Connection to a broker with at-least-once delivery.
///
/// An implementation must limit how long `publish` and `ack` can take.
pub trait Broker: Send + Sync + 'static {
    /// Handle for one delivered message.
    type Delivery: Delivery;

    /// Waits for the next message.
    ///
    /// Dropping the returned future must not lose a message.
    fn receive(&self) -> impl Future<Output = Result<Self::Delivery, BrokerError>> + Send;

    /// Sends a message.
    fn publish(&self, message: Message) -> impl Future<Output = Result<(), BrokerError>> + Send;
}
