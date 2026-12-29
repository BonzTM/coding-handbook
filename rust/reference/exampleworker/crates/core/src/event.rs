/// Identity of an event. Redeliveries and replays carry the same one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EventKey {
    source: String,
    id: String,
}

impl EventKey {
    /// Builds the key from the producer's name and its event id.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] when a part is empty, long, or not visible
    /// ASCII. The attempt counter must be able to store every key.
    pub fn parse(source: &str, id: &str) -> Result<Self, InvalidEvent> {
        Ok(Self {
            source: identifier("source", source)?,
            id: identifier("id", id)?,
        })
    }

    /// Returns the producer.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Returns the event id, which is unique for one producer.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Widget an event is about. Order matters only between events that share it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WidgetKey {
    tenant: String,
    widget: String,
}

impl WidgetKey {
    /// Builds a key from the tenant and the widget id.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] when a part is empty, long, or not visible
    /// ASCII.
    pub fn parse(tenant: &str, widget: &str) -> Result<Self, InvalidEvent> {
        Ok(Self {
            tenant: identifier("tenantid", tenant)?,
            widget: identifier("subject", widget)?,
        })
    }

    /// Returns the owning tenant.
    #[must_use]
    pub fn tenant(&self) -> &str {
        &self.tenant
    }

    /// Returns the widget id within the tenant.
    #[must_use]
    pub fn widget(&self) -> &str {
        &self.widget
    }
}

/// Display name of a widget. Never empty, and free of control characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetName(String);

impl WidgetName {
    /// Checks a name.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] when the name breaks the rule above.
    pub fn parse(raw: &str) -> Result<Self, InvalidEvent> {
        if raw.is_empty() || raw.chars().any(char::is_control) {
            return Err(InvalidEvent::new("data.name is empty or not plain text"));
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Position of a change in the history of one widget. Starts at 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(i64);

impl Version {
    /// Checks a version.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEvent`] for a number below 1.
    pub fn parse(raw: i64) -> Result<Self, InvalidEvent> {
        if raw < 1 {
            return Err(InvalidEvent::new("data.version is below 1"));
        }
        Ok(Self(raw))
    }

    /// Returns the number.
    #[must_use]
    pub fn get(self) -> i64 {
        self.0
    }
}

/// What happened to the widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetChange {
    /// The widget was created with this name.
    Created(WidgetName),
    /// The widget was deleted.
    Deleted,
}

/// A validated widget event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetEvent {
    /// Identity, used to drop redeliveries.
    pub key: EventKey,
    /// Widget the event is about.
    pub widget: WidgetKey,
    /// Order of this change among the changes of the widget.
    pub version: Version,
    /// What happened.
    pub change: WidgetChange,
}

/// The message is not a valid event, however often it is retried.
///
/// The reason names the rule and never a value, because it reaches the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct InvalidEvent(String);

impl InvalidEvent {
    /// Names the rule that the message breaks.
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

fn identifier(field: &str, value: &str) -> Result<String, InvalidEvent> {
    const MAX_BYTES: usize = 255;
    let valid =
        (1..=MAX_BYTES).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_graphic());
    if !valid {
        return Err(InvalidEvent::new(format!(
            "{field} must have 1 to {MAX_BYTES} visible ASCII characters"
        )));
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn identifiers_are_limited_to_what_storage_accepts() {
        assert!(EventKey::parse("/widgets", &"i".repeat(255)).is_ok());
        for id in ["", "a b", "a\0", &"i".repeat(256)] {
            let error = EventKey::parse("/widgets", id).unwrap_err();
            assert!(error.to_string().starts_with("id must have"));
        }
    }

    proptest! {
        #[test]
        fn a_rejected_value_is_not_in_the_reason(name in "[a-z]{12}") {
            let reason = WidgetName::parse(&format!("{name}\n")).unwrap_err();
            prop_assert!(!reason.to_string().contains(&name));
        }
    }
}
