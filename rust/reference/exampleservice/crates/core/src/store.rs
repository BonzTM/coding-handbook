use std::error::Error;

use jiff::Timestamp;

use crate::{Cursor, Fingerprint, IdempotencyKey, TenantId, Widget, WidgetId};

/// Widget to persist, with the record that makes the write safe to retry.
#[derive(Debug, Clone)]
pub struct NewWidget {
    /// Widget to insert.
    pub widget: Widget,
    /// Key the client sent.
    pub key: IdempotencyKey,
    /// Digest of the request the key belongs to.
    pub fingerprint: Fingerprint,
    /// Instant after which the key can be used again.
    pub key_expires_at: Timestamp,
}

/// Result of a create request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateOutcome {
    /// This request inserted the widget.
    Created(Widget),
    /// An earlier request with the same key inserted it.
    Replayed(Widget),
}

/// Failure reported by a [`WidgetStore`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The tenant already has a widget with this id.
    #[error("widget id is taken")]
    AlreadyExists,
    /// The key belongs to a request with another fingerprint.
    #[error("idempotency key belongs to another request")]
    IdempotencyKeyReused,
    /// Another transaction holds the key.
    #[error("idempotency key is locked by a running request")]
    InProgress,
    /// The storage engine failed.
    #[error("storage engine failed")]
    Unavailable(#[source] Box<dyn Error + Send + Sync>),
}

/// Storage the widget service needs.
///
/// Implementations scope every query by tenant. The futures are declared
/// `Send` because callers run on a multi-threaded runtime.
pub trait WidgetStore: Send + Sync + 'static {
    /// Inserts the widget and its idempotency record in one atomic step.
    fn create(
        &self,
        new: NewWidget,
    ) -> impl Future<Output = Result<CreateOutcome, StoreError>> + Send;

    /// Returns the widget, or `None` when the tenant has no such id.
    fn get(
        &self,
        tenant: &TenantId,
        id: &WidgetId,
    ) -> impl Future<Output = Result<Option<Widget>, StoreError>> + Send;

    /// Returns up to `limit` widgets after the cursor, ordered by
    /// `(created_at, id)`.
    fn list(
        &self,
        tenant: &TenantId,
        after: Option<&Cursor>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<Widget>, StoreError>> + Send;

    /// Deletes idempotency records that expired before `now`.
    fn purge_expired_keys(
        &self,
        now: Timestamp,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;

    /// Checks that storage can serve requests.
    fn ping(&self) -> impl Future<Output = Result<(), StoreError>> + Send;
}
