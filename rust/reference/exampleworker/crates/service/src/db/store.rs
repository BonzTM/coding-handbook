//! Inbox, catalog, and dead letters. The macros check each statement against
//! the schema.

use exampleworker_core::{
    Announcement, Decision, Entry, EventKey, Version, WidgetEvent, WidgetName,
};
use jiff::Timestamp;
use sqlx::{
    PgConnection, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

use super::fault::DbFault;
use crate::messaging::{
    Applied, ApplyError, Attempt, DeadLetter, EventStore, StoreError, current_traceparent, encode,
};

/// Part of the inbox key. Without it, a second consumer in this database would
/// take the event for a duplicate.
pub(super) const CONSUMER: &str = "catalog";

/// Stores consumed events and their effects in `PostgreSQL`.
#[derive(Debug, Clone)]
pub struct PgStore {
    pub(super) pool: PgPool,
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

    /// Deletes up to `limit` inbox rows older than `days`, and returns how many.
    ///
    /// The time must exceed the retention of the stream. A replay from the
    /// stream could otherwise apply an event again.
    ///
    /// # Errors
    ///
    /// Fails when storage fails.
    pub async fn purge_inbox(&self, days: i32, limit: i64) -> Result<u64, StoreError> {
        sqlx::query!(
            "DELETE FROM inbox_events WHERE (consumer, source, id) IN (
                 SELECT consumer, source, id FROM inbox_events
                 WHERE seen_at < now() - make_interval(days => $1)
                 LIMIT $2)",
            days,
            limit,
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(failed)
    }
}

impl EventStore for PgStore {
    async fn begin_attempt(&self, key: &EventKey) -> Result<Attempt, StoreError> {
        let row = sqlx::query!(
            r#"INSERT INTO inbox_events AS seen (consumer, source, id, attempts)
               VALUES ($1, $2, $3, 1)
               ON CONFLICT (consumer, source, id) DO UPDATE
                 SET attempts = seen.attempts + (seen.settled_at IS NULL)::int
               RETURNING attempts, settled_at IS NOT NULL AS "settled!""#,
            CONSUMER,
            key.source(),
            key.id(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(failed)?;
        Ok(if row.settled {
            Attempt::AlreadySettled
        } else {
            Attempt::Number(row.attempts.unsigned_abs())
        })
    }

    async fn take_back_attempt(&self, key: &EventKey) -> Result<(), StoreError> {
        sqlx::query!(
            "UPDATE inbox_events SET attempts = attempts - 1
             WHERE consumer = $1 AND source = $2 AND id = $3
               AND settled_at IS NULL AND attempts > 0",
            CONSUMER,
            key.source(),
            key.id(),
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(failed)
    }

    async fn apply(&self, event: &WidgetEvent) -> Result<Applied, ApplyError> {
        // Dropping the transaction on an early return rolls it back.
        let mut tx = self.pool.begin().await.map_err(failed)?;
        if !settle(&mut tx, &event.key).await? {
            return Ok(Applied::Duplicate);
        }
        lock_widget(&mut tx, event).await?;
        let current = find_entry(&mut tx, event).await?;
        let decision = exampleworker_core::decide(current.as_ref(), event)?;
        let applied = if let Decision::Store(entry, announcement) = decision {
            store_entry(&mut tx, event, &entry).await?;
            announce(&mut tx, event, &announcement).await?;
            Applied::Processed
        } else {
            Applied::Outdated
        };
        tx.commit().await.map_err(failed)?;
        Ok(applied)
    }

    async fn park(&self, letter: &DeadLetter) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await.map_err(failed)?;
        sqlx::query!(
            "INSERT INTO dead_letters (consumer, topic, body, class, reason, source, event_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            CONSUMER,
            letter.message.topic,
            letter.message.body,
            letter.class.as_str(),
            // PostgreSQL cannot store NUL in text.
            letter.reason.replace('\0', ""),
            letter.key.as_ref().map(EventKey::source),
            letter.key.as_ref().map(EventKey::id),
        )
        .execute(&mut *tx)
        .await
        .map_err(failed)?;
        if let Some(key) = &letter.key {
            // A failed acknowledgement must not park the event again.
            settle(&mut tx, key).await?;
        }
        tx.commit().await.map_err(failed)
    }

    async fn check(&self) -> Result<(), StoreError> {
        sqlx::query("SELECT 1")
            .execute(&self.checks)
            .await
            .map(|_| ())
            .map_err(failed)
    }

    async fn parked(&self) -> Result<u64, StoreError> {
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM dead_letters WHERE consumer = $1"#,
            CONSUMER,
        )
        .fetch_one(&self.pool)
        .await
        .map(i64::unsigned_abs)
        .map_err(failed)
    }
}

/// Marks the event as finished. Returns `false` when it was finished before.
async fn settle(tx: &mut PgConnection, key: &EventKey) -> Result<bool, StoreError> {
    sqlx::query!(
        "UPDATE inbox_events SET settled_at = now()
         WHERE consumer = $1 AND source = $2 AND id = $3 AND settled_at IS NULL",
        CONSUMER,
        key.source(),
        key.id(),
    )
    .execute(tx)
    .await
    .map(|done| done.rows_affected() == 1)
    .map_err(failed)
}

/// Lets one transaction at a time work on a widget, even before the widget has
/// a row. The order in the outbox then matches the order of the changes.
async fn lock_widget(tx: &mut PgConnection, event: &WidgetEvent) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1 || ' ' || $2, 0))",
        event.widget.tenant(),
        event.widget.widget(),
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(failed)
}

async fn find_entry(
    tx: &mut PgConnection,
    event: &WidgetEvent,
) -> Result<Option<Entry>, StoreError> {
    let row = sqlx::query!(
        "SELECT version, name FROM catalog_entries WHERE tenant_id = $1 AND widget_id = $2",
        event.widget.tenant(),
        event.widget.widget(),
    )
    .fetch_optional(tx)
    .await
    .map_err(failed)?;
    let Some(row) = row else { return Ok(None) };
    // Rows pass the same checks as events, so a bad row fails here.
    let name = row.name.as_deref().map(WidgetName::parse).transpose();
    Ok(Some(Entry {
        version: Version::parse(row.version).map_err(|error| StoreError(error.into()))?,
        name: name.map_err(|error| StoreError(error.into()))?,
    }))
}

async fn store_entry(
    tx: &mut PgConnection,
    event: &WidgetEvent,
    entry: &Entry,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO catalog_entries (tenant_id, widget_id, version, name)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (tenant_id, widget_id) DO UPDATE
           SET version = EXCLUDED.version, name = EXCLUDED.name",
        event.widget.tenant(),
        event.widget.widget(),
        entry.version.get(),
        entry.name.as_ref().map(WidgetName::as_str),
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(failed)
}

async fn announce(
    tx: &mut PgConnection,
    event: &WidgetEvent,
    announcement: &Announcement,
) -> Result<(), StoreError> {
    let trace = current_traceparent();
    let next = encode(announcement, event, trace, Timestamp::now());
    let next = next.map_err(|error| StoreError(error.into()))?;
    sqlx::query!(
        "INSERT INTO outbox_events (id, topic, subject, body) VALUES ($1, $2, $3, $4)",
        next.id,
        next.message.topic,
        next.subject,
        next.message.body,
    )
    .execute(tx)
    .await
    .map(|_| ())
    .map_err(failed)
}

pub(super) fn failed(error: sqlx::Error) -> StoreError {
    StoreError(Box::new(DbFault::from(error)))
}
