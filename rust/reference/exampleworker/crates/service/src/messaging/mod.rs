//! Event delivery: consume once in effect, retry, park, and publish.
//!
//! The rules are in `platform/events.md` of the handbook. This module knows
//! neither the broker nor the database.

mod broker;
mod consumer;
mod envelope;
mod relay;
mod store;
mod trace;

pub use broker::{Broker, BrokerError, Delivery, Message};
pub(crate) use consumer::ATTEMPT_LIMIT;
pub use consumer::{Consumer, Health};
pub use envelope::{CONSUMED, decode, encode};
pub(crate) use relay::{BROKER_LIMIT, within};
pub use relay::{Outbox, OutboxBatch, OutboxMessage, Relay};
pub use store::{Applied, ApplyError, Attempt, DeadLetter, EventStore, FailureClass, StoreError};
pub(crate) use trace::current_traceparent;
