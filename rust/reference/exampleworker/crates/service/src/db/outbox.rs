//! The outbox table.

use std::{num::NonZeroU32, time::Duration};

use sqlx::{PgConnection, Postgres, Transaction};

use super::store::{CONSUMER, PgStore, failed};
use crate::messaging::{BROKER_LIMIT, Message, Outbox, OutboxBatch, OutboxMessage, StoreError};

/// Any constant works, as long as no other lock in this database uses it.
pub(super) const RELAY_LOCK: i64 = 0x6f75_7462_6f78;
const MAX_REFUSALS: i32 = 5;
const IDLE_MARGIN: Duration = Duration::from_secs(9);

/// Outbox rows that this process has locked.
#[derive(Debug)]
pub struct PgBatch {
    tx: Transaction<'static, Postgres>,
    messages: Vec<OutboxMessage>,
}

impl Outbox for PgStore {
    type Batch = PgBatch;

    async fn lock(&self, limit: NonZeroU32) -> Result<Option<PgBatch>, StoreError> {
        let mut tx = self.pool.begin().await.map_err(failed)?;
        let locked = sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_xact_lock($1) AS "locked!""#,
            RELAY_LOCK
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(failed)?;
        if !locked {
            return Ok(None);
        }
        allow_slow_broker(&mut tx).await?;
        let messages = sqlx::query!(
            "SELECT id, topic, subject, body FROM outbox_events ORDER BY position LIMIT $1",
            i64::from(limit.get()),
        )
        .map(|row| OutboxMessage {
            id: row.id,
            subject: row.subject,
            message: Message {
                topic: row.topic,
                body: row.body,
            },
        })
        .fetch_all(&mut *tx)
        .await
        .map_err(failed)?;
        Ok(Some(PgBatch { tx, messages }))
    }

    async fn age(&self) -> Result<Duration, StoreError> {
        let seconds = sqlx::query_scalar!(
            r#"SELECT coalesce(extract(epoch FROM now() - min(created_at)), 0)::bigint AS "age!"
               FROM outbox_events"#
        )
        .fetch_one(&self.pool)
        .await
        .map_err(failed)?;
        Ok(Duration::from_secs(seconds.unsigned_abs()))
    }
}

/// Lets the transaction wait for the broker. The shorter idle limit of a role
/// or a server would end the session between two messages, and the marks of the
/// batch would be lost.
pub(super) async fn allow_slow_broker(tx: &mut PgConnection) -> Result<(), StoreError> {
    let limit = (BROKER_LIMIT + IDLE_MARGIN).as_millis();
    sqlx::query_scalar!(
        "SELECT set_config('idle_in_transaction_session_timeout', $1, true)",
        format!("{limit}ms"),
    )
    .fetch_one(tx)
    .await
    .map(|_| ())
    .map_err(failed)
}

impl OutboxBatch for PgBatch {
    fn take(&mut self) -> Vec<OutboxMessage> {
        std::mem::take(&mut self.messages)
    }

    async fn sent(&mut self, id: &str) -> Result<(), StoreError> {
        sqlx::query!("DELETE FROM outbox_events WHERE id = $1", id)
            .execute(&mut *self.tx)
            .await
            .map(|_| ())
            .map_err(failed)
    }

    async fn refused(&mut self, id: &str, reason: &str) -> Result<bool, StoreError> {
        let refusals = sqlx::query_scalar!(
            "UPDATE outbox_events SET refusals = refusals + 1 WHERE id = $1 RETURNING refusals",
            id,
        )
        .fetch_one(&mut *self.tx)
        .await
        .map_err(failed)?;
        if refusals < MAX_REFUSALS {
            return Ok(false);
        }
        sqlx::query!(
            "WITH refused AS (DELETE FROM outbox_events WHERE id = $1 RETURNING topic, body)
             INSERT INTO dead_letters (consumer, topic, body, class, reason)
             SELECT $3, topic, body, 'exhausted', $2 FROM refused",
            id,
            reason,
            CONSUMER,
        )
        .execute(&mut *self.tx)
        .await
        .map_err(failed)?;
        Ok(true)
    }

    async fn commit(self) -> Result<(), StoreError> {
        self.tx.commit().await.map_err(failed)
    }
}
