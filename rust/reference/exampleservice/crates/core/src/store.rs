use std::error::Error;

use jiff::Timestamp;

use crate::{Cursor, Fingerprint, Scope, TenantId, Widget, WidgetId};

/// Widget to persist, with the record that makes the write safe to retry.
#[derive(Debug, Clone)]
pub struct NewWidget {
    /// Widget to insert.
    pub widget: Widget,
    /// Owner of the stored reply.
    pub scope: Scope,
    /// Digest of the request the key belongs to.
    pub fingerprint: Fingerprint,
    /// Reply to store for a retry.
    pub reply: Reply,
    /// Instant after which the key can be used again.
    pub expires_at: Timestamp,
}

/// Encoded reply of the transport. This crate stores it and never reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Status code of the transport.
    pub status: u16,
    /// Address of the created resource.
    pub location: String,
    /// Encoded body.
    pub body: Vec<u8>,
}

/// Result of a create request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateOutcome {
    /// This request inserted the widget.
    Created(Reply),
    /// An earlier request with the same key inserted it.
    Replayed(Reply),
}

/// Failure reported by a [`WidgetStore`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The tenant already has a widget with this name.
    #[error("widget name is taken")]
    NameTaken,
    /// The key belongs to a request with another fingerprint.
    #[error("idempotency key belongs to another request")]
    IdempotencyKeyReused,
    /// Another transaction holds the key.
    #[error("idempotency key is locked by a running request")]
    InProgress,
    /// The storage engine does not answer. Trying again later can succeed. The
    /// text of the source must not quote data.
    #[error("storage is unavailable")]
    Unavailable(#[source] Box<dyn Error + Send + Sync>),
    /// Storage refused a statement, or holds a value that this version cannot
    /// read. This is a bug, so trying again does not help.
    #[error("storage refused the work")]
    Fault(#[source] Box<dyn Error + Send + Sync>),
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
        id: WidgetId,
    ) -> impl Future<Output = Result<Option<Widget>, StoreError>> + Send;

    /// Returns up to `limit` widgets after the cursor, ordered by
    /// `(created_at, id)`.
    fn list(
        &self,
        tenant: &TenantId,
        after: Option<&Cursor>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<Widget>, StoreError>> + Send;

    /// Deletes up to `limit` idempotency records that expired before `now`, and
    /// returns how many.
    fn purge_expired_keys(
        &self,
        now: Timestamp,
        limit: u16,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;

    /// Checks that storage can serve requests.
    fn ping(&self) -> impl Future<Output = Result<(), StoreError>> + Send;
}
