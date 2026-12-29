use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, MutexGuard, PoisonError},
};

use jiff::Timestamp;

use crate::{
    CreateOutcome, Cursor, Fingerprint, NewWidget, Reply, Scope, StoreError, TenantId, Widget,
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
    replies: HashMap<Scope, StoredReply>,
}

#[derive(Debug)]
struct StoredReply {
    fingerprint: Fingerprint,
    reply: Reply,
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
        if let Some(stored) = state.replies.get(&new.scope)
            && stored.expires_at > new.widget.created_at
        {
            return if stored.fingerprint == new.fingerprint {
                Ok(CreateOutcome::Replayed(stored.reply.clone()))
            } else {
                Err(StoreError::IdempotencyKeyReused)
            };
        }
        let same_name =
            |other: &Widget| other.tenant == new.widget.tenant && other.name == new.widget.name;
        if state.widgets.values().any(same_name) {
            return Err(StoreError::NameTaken);
        }
        let id = (new.widget.tenant.clone(), new.widget.id);
        state.widgets.insert(id, new.widget);
        state.replies.insert(
            new.scope,
            StoredReply {
                fingerprint: new.fingerprint,
                reply: new.reply.clone(),
                expires_at: new.expires_at,
            },
        );
        Ok(CreateOutcome::Created(new.reply))
    }

    async fn get(&self, tenant: &TenantId, id: WidgetId) -> Result<Option<Widget>, StoreError> {
        Ok(self.state().widgets.get(&(tenant.clone(), id)).cloned())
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

    async fn purge_expired_keys(&self, now: Timestamp, limit: u16) -> Result<u64, StoreError> {
        let mut state = self.state();
        let expired = state.replies.iter();
        let expired = expired.filter(|(_, stored)| stored.expires_at <= now);
        let scopes: Vec<_> = expired
            .map(|(scope, _)| scope.clone())
            .take(usize::from(limit))
            .collect();
        for scope in &scopes {
            state.replies.remove(scope);
        }
        Ok(scopes.len() as u64)
    }

    async fn ping(&self) -> Result<(), StoreError> {
        Ok(())
    }
}
