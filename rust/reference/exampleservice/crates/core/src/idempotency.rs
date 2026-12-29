use sha2::{Digest, Sha256};

use crate::{CreateWidget, Principal};

/// The value is not an idempotency key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Idempotency-Key must have 1 to 128 characters from A-Z a-z 0-9 . _ : -")]
pub struct InvalidIdempotencyKey;

/// Client-supplied key that makes a create request safe to retry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    const MAX_BYTES: usize = 128;

    /// Checks the key.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidIdempotencyKey`] when the key is empty, too long, or
    /// contains other characters.
    pub fn parse(raw: &str) -> Result<Self, InvalidIdempotencyKey> {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte);
        if (1..=Self::MAX_BYTES).contains(&raw.len()) && raw.bytes().all(allowed) {
            Ok(Self(raw.to_owned()))
        } else {
            Err(InvalidIdempotencyKey)
        }
    }

    /// Returns the key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Owner of a stored response. Another caller must not receive it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Scope {
    /// Tenant of the caller.
    pub tenant: String,
    /// Subject of the caller.
    pub subject: String,
    /// Operation that the key belongs to.
    pub operation: &'static str,
    /// Key the client sent.
    pub key: IdempotencyKey,
}

impl Scope {
    pub(crate) fn new(caller: &Principal, operation: &'static str, key: IdempotencyKey) -> Self {
        Self {
            tenant: caller.tenant.as_str().to_owned(),
            subject: caller.subject.clone(),
            operation,
            key,
        }
    }

    /// Returns a number for a lock on this scope. Two scopes can share one,
    /// and then one of two unrelated requests is told to retry.
    #[must_use]
    pub fn lock_id(&self) -> i64 {
        let parts = [
            &self.tenant,
            &self.subject,
            self.operation,
            self.key.as_str(),
        ];
        let digest = digest(&parts);
        i64::from_be_bytes(std::array::from_fn(|index| {
            digest.get(index).copied().unwrap_or_default()
        }))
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
        Self(digest(&[command.name.as_str()]))
    }

    /// Returns the digest bytes for storage.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

fn digest(parts: &[&str]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        // The length prefix keeps ("ab", "c") distinct from ("a", "bc").
        hasher.update(part.len().to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_separates_adjacent_parts() {
        assert_ne!(digest(&["ab", "c"]), digest(&["a", "bc"]));
        assert_eq!(digest(&["ab", "c"]), digest(&["ab", "c"]));
    }

    #[test]
    fn key_accepts_only_the_documented_characters() {
        assert_eq!(
            IdempotencyKey::parse("a.B_1:-").unwrap().as_str(),
            "a.B_1:-"
        );
        for raw in ["", "a b", "a/b", "\"a\"", &"k".repeat(129)] {
            assert_eq!(IdempotencyKey::parse(raw), Err(InvalidIdempotencyKey));
        }
    }
}
