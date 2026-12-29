use std::error::Error;

use jiff::Timestamp;

use crate::{InvalidEvent, WidgetEvent};

/// Whether an event changed anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// The event was applied for the first time.
    New,
    /// The event had already been applied, so nothing changed.
    Duplicate,
}

/// Storage failed. Trying again may succeed.
#[derive(Debug, thiserror::Error)]
#[error("storage failed")]
pub struct StorageError(#[source] pub Box<dyn Error + Send + Sync>);

/// Why an event was not applied.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    /// Storage did not do the work. The event is fine, so try again.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// The event breaks a rule that needs stored state to check. Trying again
    /// cannot help.
    #[error(transparent)]
    Rejected(#[from] InvalidEvent),
}

/// Widget state built from events.
///
/// An implementation must limit how long each call can take. A call that
/// never returns stops the stream and holds up the drain.
pub trait Projection: Send + Sync + 'static {
    /// Records the event id and applies the change in one atomic step.
    ///
    /// Taking both in one call is what makes processing idempotent. If the id
    /// and the change were stored separately, a crash between the two would
    /// lose the change or apply it twice.
    fn apply(
        &self,
        event: &WidgetEvent,
        at: Timestamp,
    ) -> impl Future<Output = Result<Applied, ApplyError>> + Send;
}
