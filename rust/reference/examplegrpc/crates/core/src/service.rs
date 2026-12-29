use std::sync::Arc;

use jiff::Timestamp;

use crate::{
    Clock, CreateWidget, Cursor, Page, PageSize, Principal, Role, Widget, WidgetError, WidgetId,
    WidgetStore,
};

/// Widget use cases.
///
/// Every method takes the [`Principal`] first and authorizes it before it
/// touches storage, so no transport can skip the check.
#[derive(Debug)]
pub struct WidgetService<S> {
    store: S,
    clock: Arc<dyn Clock>,
}

impl<S: WidgetStore> WidgetService<S> {
    /// Builds the service.
    #[must_use]
    pub fn new(store: S, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    /// Creates a widget in the caller's tenant.
    ///
    /// # Errors
    ///
    /// Fails when the caller is not a writer, the id is taken, or storage
    /// fails.
    pub async fn create(
        &self,
        caller: &Principal,
        command: CreateWidget,
    ) -> Result<Widget, WidgetError> {
        caller.require(Role::Writer)?;
        let widget = Widget {
            id: command.id,
            tenant: caller.tenant.clone(),
            name: command.name,
            created_at: self.now(),
        };
        self.store.create(&widget).await?;
        Ok(widget)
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

    // Cursors carry microseconds. Truncate here, or a page would repeat the
    // last widget of the page before it.
    fn now(&self) -> Timestamp {
        let now = self.clock.now();
        Timestamp::from_microsecond(now.as_microsecond()).unwrap_or(now)
    }
}
