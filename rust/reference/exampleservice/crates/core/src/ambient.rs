use std::fmt::Debug;

use jiff::Timestamp;

use crate::WidgetId;

/// Source of the current instant and of new identifiers.
///
/// The service crate supplies the system clock and a random source. Tests
/// supply fixed values.
pub trait Ambient: Debug + Send + Sync {
    /// Returns the current instant.
    fn now(&self) -> Timestamp;

    /// Returns an identifier that no widget has.
    fn new_widget_id(&self) -> WidgetId;
}
