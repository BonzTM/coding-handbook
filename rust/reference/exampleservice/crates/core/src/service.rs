use std::{error::Error, sync::Arc, time::Duration};

use jiff::Timestamp;

use crate::{
    Ambient, CreateOutcome, CreateWidget, Cursor, IdempotencyKey, NewWidget, Page, PageSize,
    Principal, Reply, Role, Scope, Widget, WidgetError, WidgetId, WidgetStore,
};

/// How long a create request stays replayable. A client must not retry later.
const KEY_LIFETIME: Duration = Duration::from_hours(24);

/// Widget use cases.
///
/// Every method takes the [`Principal`] first and authorizes it before it
/// touches storage, so no transport can skip the check.
#[derive(Debug)]
pub struct WidgetService<S> {
    store: S,
    ambient: Arc<dyn Ambient>,
}

impl<S: WidgetStore> WidgetService<S> {
    /// Builds the service.
    #[must_use]
    pub fn new(store: S, ambient: Arc<dyn Ambient>) -> Self {
        Self { store, ambient }
    }

    /// Creates a widget, or returns the reply of an earlier request with the
    /// same key. `encode` builds the reply that is stored with the widget.
    ///
    /// # Errors
    ///
    /// Fails when the caller is not a writer, the name is taken, the key belongs
    /// to another request, or storage fails.
    pub async fn create(
        &self,
        caller: &Principal,
        command: CreateWidget,
        key: IdempotencyKey,
        encode: impl FnOnce(&Widget) -> Result<Reply, Box<dyn Error + Send + Sync>>,
    ) -> Result<CreateOutcome, WidgetError> {
        caller.require(Role::Writer)?;
        let now = self.now();
        let fingerprint = command.fingerprint();
        let widget = Widget {
            id: self.ambient.new_widget_id(),
            tenant: caller.tenant.clone(),
            name: command.name,
            created_at: now,
        };
        let new = NewWidget {
            scope: Scope::new(caller, "create_widget", key),
            fingerprint,
            reply: encode(&widget).map_err(WidgetError::Encoding)?,
            expires_at: now.saturating_add(KEY_LIFETIME).unwrap_or(Timestamp::MAX),
            widget,
        };
        Ok(self.store.create(new).await?)
    }

    /// Returns one widget from the caller's tenant.
    ///
    /// # Errors
    ///
    /// Fails when the caller is not a reader, the tenant has no such widget,
    /// or storage fails.
    pub async fn get(&self, caller: &Principal, id: WidgetId) -> Result<Widget, WidgetError> {
        caller.require(Role::Reader)?;
        self.store
            .get(&caller.tenant, id)
            .await?
            .ok_or(WidgetError::NotFound)
    }

    /// Returns one page of widgets from the caller's tenant.
    ///
    /// # Errors
    ///
    /// Fails when the caller is not a reader or storage fails.
    pub async fn list(
        &self,
        caller: &Principal,
        after: Option<&Cursor>,
        size: PageSize,
    ) -> Result<Page, WidgetError> {
        caller.require(Role::Reader)?;
        let widgets = self
            .store
            .list(&caller.tenant, after, size.get() + 1)
            .await?;
        Ok(Page::from_overfetch(widgets, size))
    }

    /// Deletes up to `limit` expired idempotency records and returns how many
    /// were removed.
    ///
    /// # Errors
    ///
    /// Fails when storage fails.
    pub async fn purge_expired_keys(&self, limit: u16) -> Result<u64, WidgetError> {
        let now = self.now();
        Ok(self.store.purge_expired_keys(now, limit).await?)
    }

    /// Checks that storage can serve requests.
    ///
    /// # Errors
    ///
    /// Fails when storage fails.
    pub async fn ready(&self) -> Result<(), WidgetError> {
        Ok(self.store.ping().await?)
    }

    // PostgreSQL and cursors carry microseconds. Truncate here so a value read
    // back equals the value returned from create, and pages do not overlap.
    fn now(&self) -> Timestamp {
        let now = self.ambient.now();
        Timestamp::from_microsecond(now.as_microsecond()).unwrap_or(now)
    }
}
