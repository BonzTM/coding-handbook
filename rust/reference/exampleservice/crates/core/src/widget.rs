use jiff::Timestamp;

use crate::{FieldViolation, Fingerprint, TenantId, ValidationError, ViolationCode};

/// Widget identifier chosen by the client. Unique within one tenant.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WidgetId(String);

impl WidgetId {
    const FIELD: &'static str = "id";
    const MAX_BYTES: usize = 64;

    /// Accepts 1 to 64 ASCII letters, digits, hyphens, or underscores.
    ///
    /// # Errors
    ///
    /// Returns the violation when the id breaks that rule.
    pub fn parse(raw: &str) -> Result<Self, FieldViolation> {
        check_length(Self::FIELD, raw, Self::MAX_BYTES)?;
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
        if !raw.bytes().all(allowed) {
            return Err(invalid_format(
                Self::FIELD,
                "must contain only letters, digits, hyphens, and underscores",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Display name of a widget.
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
        check_length(Self::FIELD, raw, Self::MAX_BYTES)?;
        if raw.chars().any(char::is_control) {
            return Err(invalid_format(
                Self::FIELD,
                "must not contain control characters",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn check_length(field: &'static str, raw: &str, max: usize) -> Result<(), FieldViolation> {
    let (code, message) = if raw.is_empty() {
        (ViolationCode::Required, "must not be empty".to_owned())
    } else if raw.len() > max {
        (
            ViolationCode::TooLong,
            format!("must be at most {max} bytes"),
        )
    } else {
        return Ok(());
    };
    Err(FieldViolation {
        field,
        code,
        message,
    })
}

fn invalid_format(field: &'static str, message: &str) -> FieldViolation {
    FieldViolation {
        field,
        code: ViolationCode::InvalidFormat,
        message: message.to_owned(),
    }
}

/// A stored widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    /// Identifier, unique within the tenant.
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
    pub(crate) id: WidgetId,
    pub(crate) name: WidgetName,
}

impl CreateWidget {
    /// Validates every field and reports all failures together.
    ///
    /// # Errors
    ///
    /// Returns a [`ValidationError`] that lists each rejected field.
    pub fn parse(id: &str, name: &str) -> Result<Self, ValidationError> {
        match (WidgetId::parse(id), WidgetName::parse(name)) {
            (Ok(id), Ok(name)) => Ok(Self { id, name }),
            (id, name) => Err(ValidationError::new(
                [id.err(), name.err()].into_iter().flatten().collect(),
            )),
        }
    }

    /// Returns the requested id.
    #[must_use]
    pub fn id(&self) -> &WidgetId {
        &self.id
    }

    pub(crate) fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_reports_every_invalid_field() {
        let error = CreateWidget::parse("bad id", &"n".repeat(129)).unwrap_err();
        let found: Vec<_> = error
            .violations()
            .iter()
            .map(|violation| (violation.field, violation.code))
            .collect();
        assert_eq!(
            found,
            [
                ("id", ViolationCode::InvalidFormat),
                ("name", ViolationCode::TooLong)
            ]
        );
    }

    #[test]
    fn create_accepts_values_at_the_limits() {
        assert!(CreateWidget::parse(&"i".repeat(64), &"n".repeat(128)).is_ok());
        assert!(CreateWidget::parse(&"i".repeat(65), "n").is_err());
    }

    #[test]
    fn names_reject_only_control_characters() {
        assert!(WidgetName::parse("Größe 5 – ✓").is_ok());
        for raw in ["a\0b", "a\nb", "\u{1b}[31m"] {
            let code = WidgetName::parse(raw).unwrap_err().code;
            assert_eq!(code, ViolationCode::InvalidFormat, "{raw:?}");
        }
    }
}
