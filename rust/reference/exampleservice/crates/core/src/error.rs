use std::fmt;

use crate::StoreError;

/// Machine-readable reason a field was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ViolationCode {
    /// The field is missing or empty.
    Required,
    /// The field is longer than the domain allows.
    TooLong,
    /// The field contains characters the domain does not accept.
    InvalidFormat,
}

/// One rejected input field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldViolation {
    /// Name of the rejected field.
    pub field: &'static str,
    /// Machine-readable reason.
    pub code: ViolationCode,
    /// Explanation that is safe to return to the caller.
    pub message: String,
}

/// Every field that failed validation in one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    violations: Vec<FieldViolation>,
}

impl ValidationError {
    pub(crate) fn new(violations: Vec<FieldViolation>) -> Self {
        Self { violations }
    }

    /// Returns the rejected fields in request order.
    #[must_use]
    pub fn violations(&self) -> &[FieldViolation] {
        &self.violations
    }
}

impl From<FieldViolation> for ValidationError {
    fn from(violation: FieldViolation) -> Self {
        Self::new(vec![violation])
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid fields:")?;
        for violation in &self.violations {
            write!(f, " {}", violation.field)?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationError {}

/// Outcome of a widget operation that did not succeed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum WidgetError {
    /// The caller lacks the role this operation needs.
    #[error("caller lacks the {required} role")]
    Forbidden {
        /// Role the operation requires.
        required: crate::Role,
    },
    /// No widget with this id exists in the caller's tenant.
    #[error("widget not found")]
    NotFound,
    /// The tenant already has a widget with this id.
    #[error("widget already exists")]
    AlreadyExists,
    /// The idempotency key was already used for a different request.
    #[error("idempotency key was used for a different request")]
    IdempotencyKeyReused,
    /// Another request holding the same idempotency key has not finished.
    #[error("a request with this idempotency key is still running")]
    InProgress,
    /// Storage failed. The source holds the detail for the log.
    #[error("storage failed")]
    Storage(#[source] StoreError),
}

impl From<StoreError> for WidgetError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::AlreadyExists => Self::AlreadyExists,
            StoreError::IdempotencyKeyReused => Self::IdempotencyKeyReused,
            StoreError::InProgress => Self::InProgress,
            StoreError::Unavailable(_) => Self::Storage(error),
        }
    }
}
