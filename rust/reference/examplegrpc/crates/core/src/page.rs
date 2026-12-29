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

    /// Reads the size that a client asked for. Zero means the default, and a
    /// larger size than the maximum becomes the maximum.
    ///
    /// # Errors
    ///
    /// Returns the violation when the size is negative.
    pub fn parse(requested: i32) -> Result<Self, FieldViolation> {
        match u16::try_from(requested) {
            Ok(0) => Ok(Self(Self::DEFAULT)),
            Ok(size) => Ok(Self(size.min(Self::MAX))),
            Err(_) if requested > 0 => Ok(Self(Self::MAX)),
            Err(_) => Err(FieldViolation {
                field: "page_size",
                code: ViolationCode::OutOfRange,
                message: "must not be negative".to_owned(),
            }),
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

/// The supplied cursor was not produced by this service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cursor is not valid")]
pub struct InvalidCursor;

impl Cursor {
    // Longest valid token: a 20-digit instant, a separator, and a 64-byte id.
    const MAX_TOKEN_BYTES: usize = 128;

    /// Encodes the position as URL-safe text.
    #[must_use]
    pub fn encode(&self) -> String {
        let micros = self.created_at.as_microsecond();
        URL_SAFE_NO_PAD.encode(format!("{micros}.{}", self.id.as_str()))
    }

    /// Decodes text produced by [`Cursor::encode`].
    ///
    /// # Errors
    ///
    /// Returns [`InvalidCursor`] for any other input.
    pub fn decode(token: &str) -> Result<Self, InvalidCursor> {
        Self::try_decode(token).ok_or(InvalidCursor)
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
            id: WidgetId::parse(id).ok()?,
        })
    }
}

impl From<&Widget> for Cursor {
    fn from(widget: &Widget) -> Self {
        Self {
            created_at: widget.created_at,
            id: widget.id.clone(),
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

    use super::*;

    proptest! {
        #[test]
        fn encoded_cursor_round_trips(micros in 0_i64..4_102_444_800_000_000, id in "[A-Za-z0-9_-]{1,64}") {
            let cursor = Cursor {
                created_at: Timestamp::from_microsecond(micros).unwrap(),
                id: WidgetId::parse(&id).unwrap(),
            };
            prop_assert_eq!(Cursor::decode(&cursor.encode()), Ok(cursor));
        }

        #[test]
        fn arbitrary_text_never_panics(token in ".{0,200}") {
            if let Ok(cursor) = Cursor::decode(&token) {
                prop_assert!(!cursor.id.as_str().is_empty());
            }
        }
    }

    #[test]
    fn instants_before_the_epoch_are_rejected() {
        for micros in [-1, Timestamp::MIN.as_microsecond()] {
            let token = URL_SAFE_NO_PAD.encode(format!("{micros}.w1"));
            assert_eq!(Cursor::decode(&token), Err(InvalidCursor));
        }
    }

    #[test]
    fn page_size_defaults_clamps_and_rejects() {
        for (requested, expected) in [(0, 20), (7, 7), (500, 100), (i32::MAX, 100)] {
            assert_eq!(PageSize::parse(requested).unwrap().get(), expected);
        }
        for requested in [-1, i32::MIN] {
            let violation = PageSize::parse(requested).unwrap_err();
            assert_eq!(violation.code, ViolationCode::OutOfRange);
        }
    }
}
