use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use crate::{Cursor, StoreError, TenantId, Widget, WidgetId, WidgetStore};

type Widgets = BTreeMap<(TenantId, WidgetId), Widget>;

/// Process-local store for tests and local development. Data is lost on exit.
#[derive(Debug, Default)]
pub struct MemoryStore {
    widgets: Mutex<Widgets>,
}

impl MemoryStore {
    // Each method makes at most one map update, so state left by a panicking
    // thread is still consistent.
    fn widgets(&self) -> MutexGuard<'_, Widgets> {
        self.widgets.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl WidgetStore for MemoryStore {
    async fn create(&self, widget: &Widget) -> Result<(), StoreError> {
        let mut widgets = self.widgets();
        let key = (widget.tenant.clone(), widget.id.clone());
        if widgets.contains_key(&key) {
            return Err(StoreError::AlreadyExists);
        }
        widgets.insert(key, widget.clone());
        Ok(())
    }

    async fn get(&self, tenant: &TenantId, id: &WidgetId) -> Result<Option<Widget>, StoreError> {
        let key = (tenant.clone(), id.clone());
        Ok(self.widgets().get(&key).cloned())
    }

    async fn list(
        &self,
        tenant: &TenantId,
        after: Option<&Cursor>,
        limit: u16,
    ) -> Result<Vec<Widget>, StoreError> {
        let mut found: Vec<_> = self
            .widgets()
            .values()
            .filter(|widget| widget.tenant == *tenant)
            .filter(|widget| after.is_none_or(|cursor| Cursor::from(*widget) > *cursor))
            .cloned()
            .collect();
        found.sort_by_key(|widget| Cursor::from(widget));
        found.truncate(usize::from(limit));
        Ok(found)
    }
}
