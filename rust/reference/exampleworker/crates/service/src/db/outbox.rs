//! The outbox table and the replay of dead letters.

use std::{num::NonZeroU32, time::Duration};

use sqlx::{PgConnection, Postgres, Transaction};

use super::store::{PgStore, failed};
use crate::messaging::{
    BROKER_LIMIT, Broker, Message, Outbox, OutboxBatch, OutboxMessage, StoreError,
};

/// Any constant works, as long as no other lock in this database uses it.
const RELAY_LOCK: i64 = 0x6f75_7462_6f78;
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
async fn allow_slow_broker(tx: &mut PgConnection) -> Result<(), StoreError> {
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
             INSERT INTO dead_letters (topic, body, class, reason)
             SELECT topic, body, 'exhausted', $2 FROM refused",
            id,
            reason,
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

impl PgStore {
    /// Publishes up to `limit` dead letters again, oldest first, and returns how
    /// many. The consumer then counts their attempts from the start.
    ///
    /// # Errors
    ///
    /// Fails when storage or the broker fails. Nothing is lost then, but some
    /// messages can be published twice.
    pub async fn redrive<B: Broker>(&self, limit: NonZeroU32, broker: &B) -> anyhow::Result<usize> {
        let mut tx = self.pool.begin().await.map_err(failed)?;
        allow_slow_broker(&mut tx).await?;
        let letters = sqlx::query!(
            "DELETE FROM dead_letters WHERE position IN (
                 SELECT position FROM dead_letters ORDER BY position LIMIT $1 FOR UPDATE)
             RETURNING position, topic, body, source, event_id",
            i64::from(limit.get()),
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(failed)?;
        for letter in &letters {
            // A consumer that gets the message early waits for this row.
            sqlx::query!(
                "DELETE FROM inbox_events WHERE source = $1 AND id = $2",
                letter.source,
                letter.event_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(failed)?;
            let message = Message {
                topic: letter.topic.clone(),
                body: letter.body.clone(),
            };
            let id = format!("redrive-{}", letter.position);
            broker.publish(&id, &message).await?;
        }
        tx.commit().await.map_err(failed)?;
        Ok(letters.len())
    }
}
