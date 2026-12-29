//! The broker operations the worker needs.

use std::{error::Error, sync::Arc, time::Duration};

type Source = Box<dyn Error + Send + Sync>;

/// Encoded event and its destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Subject or topic, which is the event type.
    pub topic: String,
    /// Bytes as they were received, so any message can be parked and replayed.
    pub body: Vec<u8>,
}

/// The broker did not complete an operation. Trying again may succeed.
#[derive(Debug, thiserror::Error)]
#[error("the broker failed")]
pub struct BrokerError(#[source] pub Source);

/// Why a message was not published.
#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    /// The broker answered and does not take this message.
    #[error("the broker refused the message")]
    Refused(#[source] Source),
    /// The broker did not answer.
    #[error(transparent)]
    Unavailable(#[from] BrokerError),
}

/// A message the broker has handed to this consumer.
///
/// Each method takes ownership, so a delivery is settled at most once. If the
/// value is dropped, the broker delivers the message again when its
/// acknowledgement timeout ends. A panic or an early return can therefore
/// delay a message, but never lose it.
pub trait Delivery: Send {
    /// Returns the message.
    fn message(&self) -> &Message;

    /// Tells the broker that the message is finished.
    fn ack(self) -> impl Future<Output = Result<(), BrokerError>> + Send;

    /// Returns the message. The broker delivers it again after the delay.
    fn give_back(self, delay: Duration) -> impl Future<Output = Result<(), BrokerError>> + Send;
}

/// Connection to a broker with at-least-once delivery.
///
/// The broker must not limit the number of deliveries. It would also count the
/// messages that were returned in an outage. An implementation limits how long
/// each call except `receive` can take.
pub trait Broker: Send + Sync + 'static {
    /// Handle for one delivered message.
    type Delivery: Delivery;

    /// Waits for the next message. Dropping the future must not lose one.
    fn receive(&self) -> impl Future<Output = Result<Self::Delivery, BrokerError>> + Send;

    /// Sends a message, and returns after the broker has stored it. The broker
    /// can use `id` to drop a second publish.
    fn publish(
        &self,
        id: &str,
        message: &Message,
    ) -> impl Future<Output = Result<(), PublishError>> + Send;

    /// Returns the age of the oldest message that waits for this consumer.
    fn oldest_waiting(&self) -> impl Future<Output = Result<Duration, BrokerError>> + Send;

    /// Reports whether the connection is up.
    fn is_connected(&self) -> bool;
}

impl<B: Broker> Broker for Arc<B> {
    type Delivery = B::Delivery;

    fn receive(&self) -> impl Future<Output = Result<Self::Delivery, BrokerError>> + Send {
        B::receive(self)
    }

    fn publish(
        &self,
        id: &str,
        message: &Message,
    ) -> impl Future<Output = Result<(), PublishError>> + Send {
        B::publish(self, id, message)
    }

    fn oldest_waiting(&self) -> impl Future<Output = Result<Duration, BrokerError>> + Send {
        B::oldest_waiting(self)
    }

    fn is_connected(&self) -> bool {
        B::is_connected(self)
    }
}
