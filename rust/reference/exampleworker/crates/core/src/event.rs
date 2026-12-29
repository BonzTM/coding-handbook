/// Identifier the producer gave an event. Redeliveries carry the same id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EventId(String);

impl EventId {
    /// Wraps a non-empty id.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] when the id is empty.
    pub fn parse(raw: &str) -> Result<Self, InvalidEvent> {
        Ok(Self(required("id", raw)?))
    }

    /// Returns the id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Widget an event is about. Ordering holds only between events that share it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WidgetKey {
    /// Owning tenant.
    pub tenant: String,
    /// Widget id within the tenant.
    pub widget: String,
}

impl WidgetKey {
    /// Builds a key from two non-empty parts.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] when a part is empty.
    pub fn parse(tenant: &str, widget: &str) -> Result<Self, InvalidEvent> {
        Ok(Self {
            tenant: required("tenant_id", tenant)?,
            widget: required("widget_id", widget)?,
        })
    }
}

/// What happened to the widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetChange {
    /// The widget was created with this name.
    Created {
        /// Display name.
        name: String,
    },
    /// The widget was deleted.
    Deleted,
}

impl WidgetChange {
    /// Describes a creation.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] when the name is empty.
    pub fn created(name: &str) -> Result<Self, InvalidEvent> {
        Ok(Self::Created {
            name: required("name", name)?,
        })
    }
}

/// A validated widget event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetEvent {
    /// Identifier used to drop redeliveries.
    pub id: EventId,
    /// Widget the event is about.
    pub key: WidgetKey,
    /// What happened.
    pub change: WidgetChange,
}

/// The event can never be processed, however often it is retried.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid event: {reason}")]
pub struct InvalidEvent {
    reason: String,
}

impl InvalidEvent {
    /// Describes why the event was rejected.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

fn required(field: &str, value: &str) -> Result<String, InvalidEvent> {
    if value.is_empty() {
        return Err(InvalidEvent::new(format!("{field} is empty")));
    }
    Ok(value.to_owned())
}
