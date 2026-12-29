use std::fmt::Debug;

use jiff::Timestamp;

/// Source of the current instant.
///
/// The service crate supplies the system clock. Tests supply a fixed one.
pub trait Clock: Debug + Send + Sync {
    /// Returns the current instant.
    fn now(&self) -> Timestamp;
}
