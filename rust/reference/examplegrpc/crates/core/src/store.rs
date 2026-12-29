use std::error::Error;

use crate::{Cursor, TenantId, Widget, WidgetId};

/// Failure reported by a [`WidgetStore`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The tenant already has a widget with this id.
    #[error("widget id is taken")]
    AlreadyExists,
    /// The storage engine does not answer. Trying again later can succeed.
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
    /// Inserts the widget.
    fn create(&self, widget: &Widget) -> impl Future<Output = Result<(), StoreError>> + Send;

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
}
