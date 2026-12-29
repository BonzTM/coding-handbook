use std::fmt;

use crate::WidgetError;

/// Tenant that owns a widget. Every storage call is scoped by it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TenantId(String);

impl TenantId {
    /// Wraps a non-empty tenant id taken from a verified token.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        (!raw.is_empty()).then(|| Self(raw.to_owned()))
    }

    /// Returns the id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Permission a caller can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Role {
    /// Can read widgets in its tenant.
    Reader,
    /// Can create widgets in its tenant.
    Writer,
}

impl Role {
    /// Maps a token role name. Unknown names grant nothing.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "widgets.reader" => Some(Self::Reader),
            "widgets.writer" => Some(Self::Writer),
            _ => None,
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Reader => "widgets.reader",
            Self::Writer => "widgets.writer",
        })
    }
}

/// Authenticated caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    /// Stable caller identity, taken from the token subject.
    pub subject: String,
    /// Tenant the caller acts in.
    pub tenant: TenantId,
    /// Roles granted to the caller.
    pub roles: Vec<Role>,
}

impl Principal {
    /// Checks that the caller holds a role. A transport calls this before it
    /// reads a request, and each use case calls it again.
    ///
    /// # Errors
    ///
    /// Fails with [`WidgetError::Forbidden`] when the role is missing.
    pub fn require(&self, required: Role) -> Result<(), WidgetError> {
        if self.roles.contains(&required) {
            Ok(())
        } else {
            Err(WidgetError::Forbidden { required })
        }
    }
}
