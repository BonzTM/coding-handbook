use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::Timestamp;

use crate::{FieldViolation, ViolationCode, Widget, WidgetId};

/// Number of widgets in one page, always between 1 and [`PageSize::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSize(u16);

impl PageSize {
    /// Largest page the service returns.
    pub const MAX: u16 = 100;
    const DEFAULT: u16 = 20;
    const FIELD: &'static str = "pageSize";

    /// Reads the number that a client asked for. Uses the default when it is
    /// absent, and the maximum when it is larger.
    ///
    /// # Errors
    ///
    /// Returns the violation when the text is not a number of at least 1.
    pub fn parse(requested: Option<&str>) -> Result<Self, FieldViolation> {
        let Some(raw) = requested else {
            return Ok(Self(Self::DEFAULT));
        };
        let reject = |code, message| FieldViolation::new(Self::FIELD, code, message);
        match raw.parse::<i64>() {
            Ok(size @ 1..) => Ok(Self(
                u16::try_from(size).unwrap_or(Self::MAX).min(Self::MAX),
            )),
            Ok(_) => Err(reject(ViolationCode::OutOfRange, "must be at least 1")),
            Err(_) => Err(reject(ViolationCode::InvalidType, "must be a whole number")),
        }
    }

    /// Returns the size.
    #[must_use]
    pub fn get(self) -> u16 {
        self.0
    }
}

/// Position after the last widget of a page.
///
/// Clients treat the encoded form as opaque.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor {
    /// Creation instant of the last widget returned.
    pub created_at: Timestamp,
    /// Id of the last widget returned. Breaks ties on the instant.
    pub id: WidgetId,
}

impl Cursor {
    // Longest valid token: a 20-digit instant, a separator, and an id.
    const MAX_TOKEN_BYTES: usize = 128;
    const FIELD: &'static str = "cursor";

    /// Encodes the position as URL-safe text.
    #[must_use]
    pub fn encode(&self) -> String {
        let micros = self.created_at.as_microsecond();
        URL_SAFE_NO_PAD.encode(format!("{micros}.{}", self.id.as_uuid()))
    }

    /// Decodes text produced by [`Cursor::encode`].
    ///
    /// # Errors
    ///
    /// Returns the violation for any other input.
    pub fn decode(token: &str) -> Result<Self, FieldViolation> {
        let invalid = || {
            let message = "must be the nextCursor of an earlier page";
            FieldViolation::new(Self::FIELD, ViolationCode::InvalidFormat, message)
        };
        Self::try_decode(token).ok_or_else(invalid)
    }

    fn try_decode(token: &str) -> Option<Self> {
        if token.len() > Self::MAX_TOKEN_BYTES {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(token).ok()?;
        let text = str::from_utf8(&bytes).ok()?;
        let (micros, id) = text.split_once('.')?;
        let created_at = Timestamp::from_microsecond(micros.parse().ok()?).ok()?;
        // Clients can edit a token. PostgreSQL cannot represent the oldest
        // instants that jiff can, so they must not reach the query.
        if created_at < Timestamp::UNIX_EPOCH {
            return None;
        }
        Some(Self {
            created_at,
            id: WidgetId::parse(id)?,
        })
    }
}

impl From<&Widget> for Cursor {
    fn from(widget: &Widget) -> Self {
        Self {
            created_at: widget.created_at,
            id: widget.id,
        }
    }
}

/// One page of widgets in creation order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Widgets on this page.
    pub widgets: Vec<Widget>,
    /// Position of the next page. `None` on the last page.
    pub next: Option<Cursor>,
}

impl Page {
    /// Builds a page from a query that asked for one row more than `size`.
    pub(crate) fn from_overfetch(mut widgets: Vec<Widget>, size: PageSize) -> Self {
        let has_more = widgets.len() > usize::from(size.get());
        widgets.truncate(usize::from(size.get()));
        let next = has_more.then(|| widgets.last().map(Cursor::from)).flatten();
        Self { widgets, next }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use uuid::Uuid;

    use super::*;

    proptest! {
        #[test]
        fn encoded_cursor_round_trips(micros in 0_i64..4_102_444_800_000_000, id: u128) {
            let cursor = Cursor {
                created_at: Timestamp::from_microsecond(micros).unwrap(),
                id: WidgetId::new(Uuid::from_u128(id)),
            };
            prop_assert_eq!(Cursor::decode(&cursor.encode()), Ok(cursor));
        }

        #[test]
        fn arbitrary_text_never_panics(token in ".{0,200}") {
            if let Err(violation) = Cursor::decode(&token) {
                prop_assert_eq!(violation.code, ViolationCode::InvalidFormat);
            }
        }
    }

    #[test]
    fn instants_before_the_epoch_are_rejected() {
        for micros in [-1, Timestamp::MIN.as_microsecond()] {
            let id = Uuid::from_u128(1);
            let token = URL_SAFE_NO_PAD.encode(format!("{micros}.{id}"));
            assert!(Cursor::decode(&token).is_err());
        }
    }

    #[test]
    fn page_size_defaults_clamps_and_rejects() {
        for (requested, expected) in [
            (None, 20),
            (Some("7"), 7),
            (Some("500"), 100),
            (Some("99999999"), 100),
        ] {
            assert_eq!(PageSize::parse(requested).unwrap().get(), expected);
        }
        for (requested, code) in [
            ("0", ViolationCode::OutOfRange),
            ("-1", ViolationCode::OutOfRange),
            ("ten", ViolationCode::InvalidType),
        ] {
            assert_eq!(PageSize::parse(Some(requested)).unwrap_err().code, code);
        }
    }
}
