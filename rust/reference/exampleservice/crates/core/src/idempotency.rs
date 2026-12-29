use sha2::{Digest, Sha256};

use crate::{CreateWidget, FieldViolation, ViolationCode};

/// Client-supplied key that makes a create request safe to retry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    const FIELD: &'static str = "Idempotency-Key";
    const MAX_BYTES: usize = 128;

    /// Accepts 1 to 128 visible ASCII characters.
    ///
    /// # Errors
    ///
    /// Returns the violation when the key is empty, too long, or contains
    /// other characters.
    pub fn parse(raw: &str) -> Result<Self, FieldViolation> {
        let reject = |code, message: &str| FieldViolation {
            field: Self::FIELD,
            code,
            message: message.to_owned(),
        };
        if raw.is_empty() {
            return Err(reject(ViolationCode::Required, "must not be empty"));
        }
        if raw.len() > Self::MAX_BYTES {
            return Err(reject(
                ViolationCode::TooLong,
                "must be at most 128 characters",
            ));
        }
        if !raw.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(reject(
                ViolationCode::InvalidFormat,
                "must contain only visible ASCII characters",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Digest of a parsed command, used to detect a key reused for other input.
///
/// Hashing the parsed command instead of the raw body keeps a retry valid when
/// a client or proxy changes whitespace or field order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint([u8; 32]);

impl Fingerprint {
    pub(crate) fn of(command: &CreateWidget) -> Self {
        let mut hasher = Sha256::new();
        for part in [command.id.as_str(), command.name.as_str()] {
            // The length prefix keeps ("ab", "c") distinct from ("a", "bc").
            hasher.update(part.len().to_be_bytes());
            hasher.update(part.as_bytes());
        }
        Self(hasher.finalize().into())
    }

    /// Returns the digest bytes for storage.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint(id: &str, name: &str) -> Fingerprint {
        Fingerprint::of(&CreateWidget::parse(id, name).unwrap())
    }

    #[test]
    fn fingerprint_separates_adjacent_fields() {
        assert_ne!(fingerprint("ab", "c"), fingerprint("a", "bc"));
        assert_eq!(fingerprint("ab", "c"), fingerprint("ab", "c"));
    }

    #[test]
    fn key_rejects_empty_long_and_unprintable_values() {
        for (raw, code) in [
            ("", ViolationCode::Required),
            (&"k".repeat(129), ViolationCode::TooLong),
            ("a b", ViolationCode::InvalidFormat),
        ] {
            assert_eq!(IdempotencyKey::parse(raw).unwrap_err().code, code);
        }
        assert_eq!(IdempotencyKey::parse("k-1").unwrap().as_str(), "k-1");
    }
}
