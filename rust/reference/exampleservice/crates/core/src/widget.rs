use jiff::Timestamp;
use uuid::Uuid;

use crate::{FieldViolation, Fingerprint, TenantId, ViolationCode};

/// Widget identifier. The service creates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(Uuid);

impl WidgetId {
    /// Wraps an identifier from the identifier source or from storage.
    #[must_use]
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }

    /// Reads an identifier that a client sent back.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        Uuid::try_parse(raw).ok().map(Self)
    }

    /// Returns the identifier.
    #[must_use]
    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

/// Display name of a widget, unique within one tenant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetName(String);

impl WidgetName {
    const FIELD: &'static str = "name";
    const MAX_BYTES: usize = 128;

    /// Accepts 1 to 128 bytes of text without control characters.
    ///
    /// Control characters can forge log lines, and `PostgreSQL` cannot store
    /// NUL in text.
    ///
    /// # Errors
    ///
    /// Returns the violation when the name breaks that rule.
    pub fn parse(raw: &str) -> Result<Self, FieldViolation> {
        let (code, message) = if raw.is_empty() {
            (ViolationCode::Required, "must not be empty")
        } else if raw.len() > Self::MAX_BYTES {
            (ViolationCode::TooLong, "must be at most 128 bytes")
        } else if raw.chars().any(char::is_control) {
            let message = "must not contain control characters";
            (ViolationCode::InvalidFormat, message)
        } else {
            return Ok(Self(raw.to_owned()));
        };
        Err(FieldViolation::new(Self::FIELD, code, message))
    }

    /// Returns the name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A stored widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    /// Identifier.
    pub id: WidgetId,
    /// Owning tenant.
    pub tenant: TenantId,
    /// Display name.
    pub name: WidgetName,
    /// Creation instant.
    pub created_at: Timestamp,
}

/// Validated request to create a widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateWidget {
    pub(crate) name: WidgetName,
}

impl CreateWidget {
    /// Builds the command from checked values.
    #[must_use]
    pub fn new(name: WidgetName) -> Self {
        Self { name }
    }

    pub(crate) fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_limited_and_free_of_control_characters() {
        for name in ["Größe 5 – ✓", &"n".repeat(128)] {
            assert_eq!(WidgetName::parse(name).unwrap().as_str(), name);
        }
        for (raw, code) in [
            ("", ViolationCode::Required),
            (&"n".repeat(129), ViolationCode::TooLong),
            ("a\0b", ViolationCode::InvalidFormat),
            ("a\nb", ViolationCode::InvalidFormat),
            ("\u{1b}[31m", ViolationCode::InvalidFormat),
        ] {
            let violation = WidgetName::parse(raw).unwrap_err();
            assert_eq!((violation.field.as_ref(), violation.code), ("name", code));
        }
    }
}
