use std::{sync::Arc, time::Duration};

use jiff::Timestamp;

use crate::{
    Clock, CreateOutcome, CreateWidget, Cursor, IdempotencyKey, NewWidget, Page, PageSize,
    Principal, Role, Widget, WidgetError, WidgetId, WidgetStore,
};

/// Widget use cases.
///
/// Every method takes the [`Principal`] first and authorizes it before it
/// touches storage, so no transport can skip the check.
#[derive(Debug)]
pub struct WidgetService<S> {
    store: S,
    clock: Arc<dyn Clock>,
    key_ttl: Duration,
}

impl<S: WidgetStore> WidgetService<S> {
    /// Builds the service. `key_ttl` is how long a create stays replayable.
    #[must_use]
    pub fn new(store: S, clock: Arc<dyn Clock>, key_ttl: Duration) -> Self {
        Self {
            store,
            clock,
            key_ttl,
        }
    }

    /// Creates a widget, or returns the widget an earlier request with the
    /// same key created.
    ///
    /// # Errors
    ///
    /// Fails when the caller is not a writer, the id is taken, the key belongs
    /// to another request, or storage fails.
    pub async fn create(
        &self,
        caller: &Principal,
        command: CreateWidget,
        key: IdempotencyKey,
    ) -> Result<CreateOutcome, WidgetError> {
        caller.require(Role::Writer)?;
        let now = self.now();
        let new = NewWidget {
            fingerprint: command.fingerprint(),
            key,
            key_expires_at: now.saturating_add(self.key_ttl).unwrap_or(Timestamp::MAX),
            widget: Widget {
                id: command.id,
                tenant: caller.tenant.clone(),
                name: command.name,
                created_at: now,
            },
        };
        Ok(self.store.create(new).await?)
    }

    /// Returns one widget from the caller's tenant.
    ///
    /// # Errors
    ///
    /// Fails when the caller is not a reader, the tenant has no such widget,
    /// or storage fails.
    pub async fn get(&self, caller: &Principal, id: &WidgetId) -> Result<Widget, WidgetError> {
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

    /// Deletes expired idempotency records and returns how many were removed.
    ///
    /// # Errors
    ///
    /// Fails when storage fails.
    pub async fn purge_expired_keys(&self) -> Result<u64, WidgetError> {
        Ok(self.store.purge_expired_keys(self.now()).await?)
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
        let now = self.clock.now();
        Timestamp::from_microsecond(now.as_microsecond()).unwrap_or(now)
    }
}
