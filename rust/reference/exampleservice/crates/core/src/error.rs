use std::{borrow::Cow, fmt};

use crate::StoreError;

/// Machine-readable reason a field was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ViolationCode {
    /// The field is missing or empty.
    Required,
    /// The field has another JSON type.
    InvalidType,
    /// The field contains characters the domain does not accept.
    InvalidFormat,
    /// The number is below or above the limits.
    OutOfRange,
    /// The field is longer than the domain allows.
    TooLong,
    /// The request has a field that this operation does not know.
    UnknownField,
}

impl ViolationCode {
    /// Returns the name that clients see.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::InvalidType => "invalid_type",
            Self::InvalidFormat => "invalid_format",
            Self::OutOfRange => "out_of_range",
            Self::TooLong => "too_long",
            Self::UnknownField => "unknown_field",
        }
    }
}

/// One rejected input field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldViolation {
    /// Path of the rejected field, as the client sent it.
    pub field: Cow<'static, str>,
    /// Machine-readable reason.
    pub code: ViolationCode,
    /// Explanation that is safe to return to the caller.
    pub message: Cow<'static, str>,
}

impl FieldViolation {
    /// Describes a rejected field.
    pub fn new(
        field: impl Into<Cow<'static, str>>,
        code: ViolationCode,
        message: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            field: field.into(),
            code,
            message: message.into(),
        }
    }
}

/// Every field that failed validation in one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    violations: Vec<FieldViolation>,
}

impl ValidationError {
    /// Collects violations in request order. Pass at least one.
    #[must_use]
    pub fn from_violations(violations: Vec<FieldViolation>) -> Self {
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
        Self {
            violations: vec![violation],
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} invalid fields", self.violations.len())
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
    /// The tenant already has a widget with this name.
    #[error("another widget has this name")]
    NameTaken,
    /// The idempotency key was already used for a different request.
    #[error("the idempotency key was used for a different request")]
    IdempotencyKeyReused,
    /// Another request with the same idempotency key has not finished.
    #[error("a request with this idempotency key is still running")]
    InProgress,
    /// The transport could not encode the reply.
    #[error("cannot encode the reply")]
    Encoding(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// Storage failed. The source holds the detail for the log.
    #[error("storage failed")]
    Storage(#[source] StoreError),
}

impl From<StoreError> for WidgetError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NameTaken => Self::NameTaken,
            StoreError::IdempotencyKeyReused => Self::IdempotencyKeyReused,
            StoreError::InProgress => Self::InProgress,
            StoreError::Unavailable(_) | StoreError::Fault(_) => Self::Storage(error),
        }
    }
}
