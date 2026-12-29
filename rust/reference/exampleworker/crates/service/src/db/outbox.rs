//! The outbox table and the replay of dead letters.

use std::{num::NonZeroU32, time::Duration};

use anyhow::Context;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::store::{CONSUMER, PgStore, failed};
use crate::messaging::{
    BROKER_LIMIT, Broker, Message, Outbox, OutboxBatch, OutboxMessage, StoreError,
};

/// Any constant works, as long as no other lock in this database uses it.
const RELAY_LOCK: i64 = 0x6f75_7462_6f78;
const REDRIVE_LOCK: i64 = RELAY_LOCK + 1;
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

impl PgStore {
    /// Publishes up to `limit` dead letters again, oldest first, and returns how
    /// many. The consumer then counts their attempts from the start.
    ///
    /// # Errors
    ///
    /// Fails at the first message that storage or the broker does not take. The
    /// messages before it are published, and the others stay parked.
    pub async fn redrive<B: Broker>(&self, limit: NonZeroU32, broker: &B) -> anyhow::Result<u32> {
        // A message that is parked again meanwhile waits for the next redrive.
        let newest = sqlx::query_scalar!(
            r#"SELECT coalesce(max(position), 0) AS "newest!" FROM dead_letters"#
        )
        .fetch_one(&self.pool)
        .await
        .map_err(failed)?;
        let mut published = 0;
        while published < limit.get() {
            let next = self.redrive_oldest(newest, broker).await;
            if !next.with_context(|| format!("{published} messages were published before"))? {
                break;
            }
            published += 1;
        }
        Ok(published)
    }

    /// Publishes one dead letter in a transaction of its own. With one for all
    /// of them, a failure would restore the inbox records of messages that the
    /// broker already has, and the consumer would ignore those.
    async fn redrive_oldest<B: Broker>(&self, newest: i64, broker: &B) -> anyhow::Result<bool> {
        let mut tx = self.pool.begin().await.map_err(failed)?;
        allow_slow_broker(&mut tx).await?;
        // Two redrives at once would change the order.
        sqlx::query!("SELECT pg_advisory_xact_lock($1)", REDRIVE_LOCK)
            .execute(&mut *tx)
            .await
            .map_err(failed)?;
        let letter = sqlx::query!(
            "DELETE FROM dead_letters WHERE position = (
                 SELECT min(position) FROM dead_letters WHERE consumer = $1 AND position <= $2)
             RETURNING topic, body, source, event_id",
            CONSUMER,
            newest,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failed)?;
        let Some(letter) = letter else {
            return Ok(false);
        };
        // A consumer that gets the message early waits for this row.
        sqlx::query!(
            "DELETE FROM inbox_events WHERE consumer = $1 AND source = $2 AND id = $3",
            CONSUMER,
            letter.source,
            letter.event_id,
        )
        .execute(&mut *tx)
        .await
        .map_err(failed)?;
        let message = Message {
            topic: letter.topic,
            body: letter.body,
        };
        // The broker drops a message id that it has seen, so each publish needs
        // a new one.
        let id = format!("redrive-{}", Uuid::now_v7());
        broker.publish(&id, &message).await?;
        tx.commit().await.map_err(failed)?;
        Ok(true)
    }
}
