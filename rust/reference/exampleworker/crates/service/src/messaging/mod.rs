//! Event delivery: consume once in effect, retry, park, and publish.
//!
//! The rules are in `platform/events.md` of the handbook. This module knows
//! neither the broker nor the database.

mod broker;
mod consumer;
mod envelope;
mod relay;
mod store;

pub use broker::{Broker, BrokerError, Delivery, Message, PublishError};
pub use consumer::{Consumer, Health};
pub use envelope::{CONSUMED, decode, encode};
pub use relay::{Outbox, OutboxBatch, OutboxMessage, Relay};
pub use store::{Applied, ApplyError, Attempt, DeadLetter, EventStore, FailureClass, StoreError};
