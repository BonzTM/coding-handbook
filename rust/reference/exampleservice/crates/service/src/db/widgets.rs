//! Widget queries. The macros check each statement against the schema.

use exampleservice_core::{
    CreateOutcome, Cursor, NewWidget, StoreError, TenantId, Widget, WidgetId, WidgetName,
    WidgetStore,
};
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, PgPool, error::DatabaseError};

// https://www.postgresql.org/docs/current/errcodes-appendix.html
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// Stores widgets in `PostgreSQL`.
#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    /// Wraps an open pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct WidgetRow {
    id: String,
    name: String,
    created_at: jiff_sqlx::Timestamp,
}

impl WidgetRow {
    /// Rows pass the same checks as requests, so a bad row fails here.
    fn into_widget(self, tenant: &TenantId) -> Result<Widget, StoreError> {
        let corrupt = |violation: exampleservice_core::FieldViolation| {
            StoreError::Unavailable(format!("stored {} is invalid", violation.field).into())
        };
        Ok(Widget {
            id: WidgetId::parse(&self.id).map_err(corrupt)?,
            tenant: tenant.clone(),
            name: WidgetName::parse(&self.name).map_err(corrupt)?,
            created_at: self.created_at.to_jiff(),
        })
    }
}

impl WidgetStore for PgStore {
    async fn create(&self, new: NewWidget) -> Result<CreateOutcome, StoreError> {
        // Dropping the transaction on an early return rolls it back.
        let mut tx = self.pool.begin().await.map_err(unavailable)?;
        if !claim_key(&mut tx, &new).await? {
            return replay(&mut tx, &new).await;
        }
        insert(&mut tx, &new.widget).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(CreateOutcome::Created(new.widget))
    }

    async fn get(&self, tenant: &TenantId, id: &WidgetId) -> Result<Option<Widget>, StoreError> {
        sqlx::query_as!(
            WidgetRow,
            r#"SELECT id, name, created_at AS "created_at: _"
               FROM widgets
               WHERE tenant_id = $1 AND id = $2"#,
            tenant.as_str(),
            id.as_str(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(unavailable)?
        .map(|row| row.into_widget(tenant))
        .transpose()
    }

    async fn list(
        &self,
        tenant: &TenantId,
        after: Option<&Cursor>,
        limit: u16,
    ) -> Result<Vec<Widget>, StoreError> {
        sqlx::query_as!(
            WidgetRow,
            r#"SELECT id, name, created_at AS "created_at: _"
               FROM widgets
               WHERE tenant_id = $1
                 AND ($2::timestamptz IS NULL OR (created_at, id) > ($2, $3))
               ORDER BY created_at, id
               LIMIT $4"#,
            tenant.as_str(),
            after.map(|cursor| cursor.created_at.to_sqlx()) as _,
            after.map(|cursor| cursor.id.as_str()),
            i64::from(limit),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(unavailable)?
        .into_iter()
        .map(|row| row.into_widget(tenant))
        .collect()
    }

    async fn purge_expired_keys(&self, now: jiff::Timestamp) -> Result<u64, StoreError> {
        sqlx::query!(
            "DELETE FROM idempotency_keys WHERE expires_at <= $1",
            now.to_sqlx() as _,
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(unavailable)
    }

    async fn ping(&self) -> Result<(), StoreError> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(unavailable)
    }
}

/// Takes the idempotency key for this transaction.
///
/// Returns `false` when a finished request owns it. A concurrent request with
/// the same key waits here until the first one commits or the lock times out.
async fn claim_key(tx: &mut PgConnection, new: &NewWidget) -> Result<bool, StoreError> {
    sqlx::query!(
        "INSERT INTO idempotency_keys (tenant_id, key, fingerprint, widget_id, expires_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (tenant_id, key) DO UPDATE
           SET fingerprint = EXCLUDED.fingerprint,
               widget_id = EXCLUDED.widget_id,
               expires_at = EXCLUDED.expires_at
           WHERE idempotency_keys.expires_at <= $6",
        new.widget.tenant.as_str(),
        new.key.as_str(),
        new.fingerprint.as_bytes(),
        new.widget.id.as_str(),
        new.key_expires_at.to_sqlx() as _,
        new.widget.created_at.to_sqlx() as _,
    )
    .execute(tx)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(|error| match code(&error).as_deref() {
        Some(LOCK_NOT_AVAILABLE) => StoreError::InProgress,
        _ => unavailable(error),
    })
}

async fn replay(tx: &mut PgConnection, new: &NewWidget) -> Result<CreateOutcome, StoreError> {
    let tenant = &new.widget.tenant;
    let row = sqlx::query!(
        r#"SELECT k.fingerprint, w.id, w.name, w.created_at AS "created_at: jiff_sqlx::Timestamp"
           FROM idempotency_keys k
           JOIN widgets w ON w.tenant_id = k.tenant_id AND w.id = k.widget_id
           WHERE k.tenant_id = $1 AND k.key = $2"#,
        tenant.as_str(),
        new.key.as_str(),
    )
    .fetch_optional(tx)
    .await
    .map_err(unavailable)?
    // The record expired and was purged between the two statements.
    .ok_or(StoreError::InProgress)?;
    if row.fingerprint != new.fingerprint.as_bytes() {
        return Err(StoreError::IdempotencyKeyReused);
    }
    let stored = WidgetRow {
        id: row.id,
        name: row.name,
        created_at: row.created_at,
    };
    Ok(CreateOutcome::Replayed(stored.into_widget(tenant)?))
}

async fn insert(tx: &mut PgConnection, widget: &Widget) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO widgets (tenant_id, id, name, created_at) VALUES ($1, $2, $3, $4)",
        widget.tenant.as_str(),
        widget.id.as_str(),
        widget.name.as_str(),
        widget.created_at.to_sqlx() as _,
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(DatabaseError::is_unique_violation)
        {
            StoreError::AlreadyExists
        } else {
            unavailable(error)
        }
    })
}

fn code(error: &sqlx::Error) -> Option<String> {
    let code = error.as_database_error()?.code()?;
    Some(code.into_owned())
}

fn unavailable(error: sqlx::Error) -> StoreError {
    StoreError::Unavailable(Box::new(error))
}
