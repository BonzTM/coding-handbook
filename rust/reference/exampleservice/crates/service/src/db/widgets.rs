//! Widget queries. The macros check each statement against the schema.

use exampleservice_core::{
    CreateOutcome, Cursor, NewWidget, Reply, Scope, StoreError, TenantId, Widget, WidgetId,
    WidgetName, WidgetStore,
};
use jiff_sqlx::ToSqlx;
use sqlx::{
    PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

use super::fault::DbFault;

const UNIQUE_NAME: &str = "widgets_tenant_name_key";

/// Stores widgets in `PostgreSQL`.
#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
    /// One connection for the question whether storage answers. The other pool
    /// can be full while the database is down.
    checks: PgPool,
}

impl PgStore {
    /// Wraps an open pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        let checks = PgPoolOptions::new().max_connections(1);
        let options = PgConnectOptions::clone(&pool.connect_options());
        let checks = checks.connect_lazy_with(options);
        Self { pool, checks }
    }
}

struct WidgetRow {
    id: Uuid,
    name: String,
    created_at: jiff_sqlx::Timestamp,
}

impl WidgetRow {
    /// Rows pass the same checks as requests, so a bad row fails here.
    fn into_widget(self, tenant: &TenantId) -> Result<Widget, StoreError> {
        let name = WidgetName::parse(&self.name);
        Ok(Widget {
            id: WidgetId::new(self.id),
            tenant: tenant.clone(),
            name: name.map_err(|bad| corrupt(&bad.field))?,
            created_at: self.created_at.to_jiff(),
        })
    }
}

impl WidgetStore for PgStore {
    async fn create(&self, new: NewWidget) -> Result<CreateOutcome, StoreError> {
        // Dropping the transaction on an early return rolls it back.
        let mut tx = self.pool.begin().await.map_err(failed)?;
        if !lock_scope(&mut tx, &new.scope).await? {
            return Err(StoreError::InProgress);
        }
        if let Some(reply) = stored_reply(&mut tx, &new).await? {
            return Ok(CreateOutcome::Replayed(reply));
        }
        insert(&mut tx, &new.widget).await?;
        store_reply(&mut tx, &new).await?;
        tx.commit().await.map_err(failed)?;
        Ok(CreateOutcome::Created(new.reply))
    }

    async fn get(&self, tenant: &TenantId, id: WidgetId) -> Result<Option<Widget>, StoreError> {
        let row = sqlx::query_as!(
            WidgetRow,
            r#"SELECT id, name, created_at AS "created_at: _"
               FROM widgets
               WHERE tenant_id = $1 AND id = $2"#,
            tenant.as_str(),
            id.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(failed)?;
        row.map(|row| row.into_widget(tenant)).transpose()
    }

    async fn list(
        &self,
        tenant: &TenantId,
        after: Option<&Cursor>,
        limit: u16,
    ) -> Result<Vec<Widget>, StoreError> {
        let rows = match after {
            None => first_page(&self.pool, tenant, limit).await,
            Some(cursor) => next_page(&self.pool, tenant, cursor, limit).await,
        };
        let rows = rows.map_err(failed)?.into_iter();
        rows.map(|row| row.into_widget(tenant)).collect()
    }

    async fn purge_expired_keys(
        &self,
        now: jiff::Timestamp,
        limit: u16,
    ) -> Result<u64, StoreError> {
        sqlx::query!(
            "DELETE FROM idempotency_keys WHERE (tenant_id, subject, operation, key) IN (
                 SELECT tenant_id, subject, operation, key FROM idempotency_keys
                 WHERE expires_at <= $1
                 ORDER BY expires_at
                 LIMIT $2)",
            now.to_sqlx() as _,
            i64::from(limit),
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(failed)
    }

    async fn ping(&self) -> Result<(), StoreError> {
        sqlx::query("SELECT 1")
            .execute(&self.checks)
            .await
            .map(|_| ())
            .map_err(failed)
    }
}

/// Takes the scope for this transaction. A second request with the same key
/// gets `false` at once. An insert would wait for the first one instead.
async fn lock_scope(tx: &mut PgConnection, scope: &Scope) -> Result<bool, StoreError> {
    sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock($1) AS "locked!""#,
        scope.lock_id()
    )
    .fetch_one(tx)
    .await
    .map_err(failed)
}

async fn stored_reply(tx: &mut PgConnection, new: &NewWidget) -> Result<Option<Reply>, StoreError> {
    let row = sqlx::query!(
        "SELECT fingerprint, response_status, response_location, response_body
         FROM idempotency_keys
         WHERE tenant_id = $1 AND subject = $2 AND operation = $3 AND key = $4
           AND expires_at > $5",
        new.scope.tenant,
        new.scope.subject,
        new.scope.operation,
        new.scope.key.as_str(),
        new.widget.created_at.to_sqlx() as _,
    )
    .fetch_optional(tx)
    .await
    .map_err(failed)?;
    let Some(row) = row else { return Ok(None) };
    if row.fingerprint != new.fingerprint.as_bytes() {
        return Err(StoreError::IdempotencyKeyReused);
    }
    let status = u16::try_from(row.response_status).ok();
    Ok(Some(Reply {
        status: status.ok_or_else(|| corrupt("response_status"))?,
        location: row.response_location,
        body: row.response_body,
    }))
}

/// Replaces an expired row. No other row can exist, because this transaction
/// holds the lock of the scope.
async fn store_reply(tx: &mut PgConnection, new: &NewWidget) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO idempotency_keys (tenant_id, subject, operation, key, fingerprint,
             response_status, response_location, response_body, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (tenant_id, subject, operation, key) DO UPDATE
           SET fingerprint = EXCLUDED.fingerprint,
               response_status = EXCLUDED.response_status,
               response_location = EXCLUDED.response_location,
               response_body = EXCLUDED.response_body,
               expires_at = EXCLUDED.expires_at",
        new.scope.tenant,
        new.scope.subject,
        new.scope.operation,
        new.scope.key.as_str(),
        new.fingerprint.as_bytes(),
        i32::from(new.reply.status),
        new.reply.location,
        new.reply.body,
        new.expires_at.to_sqlx() as _,
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(failed)
}

async fn insert(tx: &mut PgConnection, widget: &Widget) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO widgets (id, tenant_id, name, created_at) VALUES ($1, $2, $3, $4)",
        widget.id.as_uuid(),
        widget.tenant.as_str(),
        widget.name.as_str(),
        widget.created_at.to_sqlx() as _,
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(|error| match error.as_database_error() {
        Some(refused) if refused.constraint() == Some(UNIQUE_NAME) => StoreError::NameTaken,
        _ => failed(error),
    })
}

// One statement with `$2 IS NULL OR …` can get a plan that reads every row of
// the tenant for each page.
async fn first_page(pool: &PgPool, tenant: &TenantId, limit: u16) -> sqlx::Result<Vec<WidgetRow>> {
    sqlx::query_as!(
        WidgetRow,
        r#"SELECT id, name, created_at AS "created_at: _"
           FROM widgets
           WHERE tenant_id = $1
           ORDER BY created_at, id
           LIMIT $2"#,
        tenant.as_str(),
        i64::from(limit),
    )
    .fetch_all(pool)
    .await
}

async fn next_page(
    pool: &PgPool,
    tenant: &TenantId,
    after: &Cursor,
    limit: u16,
) -> sqlx::Result<Vec<WidgetRow>> {
    sqlx::query_as!(
        WidgetRow,
        r#"SELECT id, name, created_at AS "created_at: _"
           FROM widgets
           WHERE tenant_id = $1 AND (created_at, id) > ($2, $3)
           ORDER BY created_at, id
           LIMIT $4"#,
        tenant.as_str(),
        after.created_at.to_sqlx() as _,
        after.id.as_uuid(),
        i64::from(limit),
    )
    .fetch_all(pool)
    .await
}

fn corrupt(column: &str) -> StoreError {
    StoreError::Fault(format!("stored {column} is invalid").into())
}

fn failed(error: sqlx::Error) -> StoreError {
    let fault = DbFault::from(error);
    if fault.is_outage() {
        StoreError::Unavailable(Box::new(fault))
    } else {
        StoreError::Fault(Box::new(fault))
    }
}
