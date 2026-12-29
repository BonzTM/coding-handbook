use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::Timestamp;

use crate::{
    CreateOutcome, Cursor, Fingerprint, IdempotencyKey, NewWidget, StoreError, TenantId, Widget,
    WidgetId, WidgetStore,
};

/// Process-local store for tests and local development. Data is lost on exit.
#[derive(Debug, Default)]
pub struct MemoryStore {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    widgets: BTreeMap<(TenantId, WidgetId), Widget>,
    keys: HashMap<(TenantId, IdempotencyKey), KeyRecord>,
}

#[derive(Debug)]
struct KeyRecord {
    fingerprint: Fingerprint,
    widget: Widget,
    expires_at: Timestamp,
}

impl MemoryStore {
    // Each method finishes its map updates before it can fail, so state left
    // by a panicking thread is still consistent.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl WidgetStore for MemoryStore {
    async fn create(&self, new: NewWidget) -> Result<CreateOutcome, StoreError> {
        let mut state = self.state();
        let key = (new.widget.tenant.clone(), new.key);
        if let Some(record) = state.keys.get(&key)
            && record.expires_at > new.widget.created_at
        {
            return if record.fingerprint == new.fingerprint {
                Ok(CreateOutcome::Replayed(record.widget.clone()))
            } else {
                Err(StoreError::IdempotencyKeyReused)
            };
        }
        let id = (new.widget.tenant.clone(), new.widget.id.clone());
        if state.widgets.contains_key(&id) {
            return Err(StoreError::AlreadyExists);
        }
        state.widgets.insert(id, new.widget.clone());
        state.keys.insert(
            key,
            KeyRecord {
                fingerprint: new.fingerprint,
                widget: new.widget.clone(),
                expires_at: new.key_expires_at,
            },
        );
        Ok(CreateOutcome::Created(new.widget))
    }

    async fn get(&self, tenant: &TenantId, id: &WidgetId) -> Result<Option<Widget>, StoreError> {
        let key = (tenant.clone(), id.clone());
        Ok(self.state().widgets.get(&key).cloned())
    }

    async fn list(
        &self,
        tenant: &TenantId,
        after: Option<&Cursor>,
        limit: u16,
    ) -> Result<Vec<Widget>, StoreError> {
        let mut widgets: Vec<_> = self
            .state()
            .widgets
            .values()
            .filter(|widget| widget.tenant == *tenant)
            .filter(|widget| after.is_none_or(|cursor| Cursor::from(*widget) > *cursor))
            .cloned()
            .collect();
        widgets.sort_by_key(|widget| Cursor::from(widget));
        widgets.truncate(usize::from(limit));
        Ok(widgets)
    }

    async fn purge_expired_keys(&self, now: Timestamp) -> Result<u64, StoreError> {
        let mut state = self.state();
        let before = state.keys.len();
        state.keys.retain(|_, record| record.expires_at > now);
        Ok(u64::try_from(before - state.keys.len()).unwrap_or(u64::MAX))
    }

    async fn ping(&self) -> Result<(), StoreError> {
        Ok(())
    }
}
