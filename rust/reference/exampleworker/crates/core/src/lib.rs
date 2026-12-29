//! Widget event rules, retry policy, and the storage contract they need.
//!
//! This crate has no broker client, database driver, or async runtime.

mod backoff;
mod clock;
mod event;
mod projection;

pub use backoff::Backoff;
pub use clock::Clock;
pub use event::{EventId, InvalidEvent, WidgetChange, WidgetEvent, WidgetKey};
pub use projection::{Applied, ApplyError, Projection, StorageError};
