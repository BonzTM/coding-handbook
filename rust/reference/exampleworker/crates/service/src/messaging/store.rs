//! The storage operations the consumer needs.

use std::error::Error;

use exampleworker_core::{EventKey, Rejected, WidgetEvent};

use super::broker::Message;

/// Storage did not do the work.
///
/// This does not say whether storage is down or refuses this one event. Only
/// [`EventStore::check`] does.
#[derive(Debug, thiserror::Error)]
#[error("storage failed")]
pub struct StoreError(#[source] pub Box<dyn Error + Send + Sync>);

/// Number of the attempt that starts now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attempt {
    /// The event is not applied yet. The first attempt is 1.
    Number(u32),
    /// An earlier delivery was applied or parked.
    AlreadySettled,
}

/// What a finished attempt did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// The event changed the catalog.
    Processed,
    /// The catalog has a newer version, so nothing changed.
    Outdated,
    /// Another delivery of the event was applied meanwhile.
    Duplicate,
}

/// Why an attempt failed.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    /// Storage did not do the work.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The event breaks a rule. Trying again cannot help.
    #[error(transparent)]
    Rejected(#[from] Rejected),
}

/// Why a message was parked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureClass {
    /// The message is not a valid event.
    Invalid,
    /// A domain rule rejects the event.
    Permanent,
    /// Every attempt failed.
    Exhausted,
}

impl FailureClass {
    /// Returns the name used in storage, logs, and metrics.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::Permanent => "permanent",
            Self::Exhausted => "exhausted",
        }
    }
}

/// A message that needs an operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadLetter {
    /// The original message, so it can be sent again.
    pub message: Message,
    /// Identity of the event. `None` when the message is not an event.
    pub key: Option<EventKey>,
    /// Why it was parked.
    pub class: FailureClass,
    /// What went wrong, for the operator.
    pub reason: String,
}

/// The consumer's own database.
pub trait EventStore: Send + Sync + 'static {
    /// Counts an attempt in its own short transaction, before the work. A
    /// process that dies on an event has then counted it.
    fn begin_attempt(
        &self,
        key: &EventKey,
    ) -> impl Future<Output = Result<Attempt, StoreError>> + Send;

    /// Takes back one attempt that an outage ended.
    fn take_back_attempt(
        &self,
        key: &EventKey,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Marks the event as applied and changes the catalog in one transaction.
    ///
    /// One method owns both steps. If they were separate, a crash between them
    /// would lose the change or apply it twice.
    fn apply(
        &self,
        event: &WidgetEvent,
    ) -> impl Future<Output = Result<Applied, ApplyError>> + Send;

    /// Stores a dead letter, and marks its event as finished in the same
    /// transaction. A failed acknowledgement then does not park it again.
    fn park(&self, letter: &DeadLetter) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Asks storage for an answer. A failure means an outage.
    fn check(&self) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Returns the number of parked messages.
    fn parked(&self) -> impl Future<Output = Result<u64, StoreError>> + Send;
}
