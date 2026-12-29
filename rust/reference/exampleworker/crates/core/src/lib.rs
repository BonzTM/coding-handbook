//! Catalog rules, event types, and the retry policy.
//!
//! This crate has no broker client, database driver, or async runtime.

mod backoff;
mod catalog;
mod event;

pub use backoff::Backoff;
pub use catalog::{Announcement, Decision, Entry, Rejected, decide};
pub use event::{
    EventKey, InvalidEvent, Version, WidgetChange, WidgetEvent, WidgetKey, WidgetName,
};
