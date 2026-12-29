//! Publishes dead letters again.

use std::{error::Error, num::NonZeroU32};

use anyhow::Context;
use tracing::warn;
use uuid::Uuid;

use super::{
    outbox::{RELAY_LOCK, allow_slow_broker},
    store::{CONSUMER, PgStore, failed},
};
use crate::messaging::{Broker, Message, within};

/// Any constant works, as long as no other lock in this database uses it.
const REDRIVE_LOCK: i64 = RELAY_LOCK + 1;

/// Result of a redrive.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Redriven {
    /// Number of messages that the broker has again.
    pub published: u32,
    /// Names of the messages that the broker refused. They stay parked.
    pub kept: Vec<String>,
}

/// One dead letter that was handled.
struct Handled {
    position: i64,
    /// Name of the letter, when the broker refused it.
    kept: Option<String>,
}

impl PgStore {
    /// Publishes up to `limit` dead letters again, oldest first. The consumer
    /// then counts their attempts from the start. A message that the broker
    /// refuses stays, and does not hold up the others.
    ///
    /// # Errors
    ///
    /// Fails when storage or the broker does not answer. The messages before
    /// that are published, and the others stay parked.
    pub async fn redrive<B: Broker>(
        &self,
        limit: NonZeroU32,
        broker: &B,
    ) -> anyhow::Result<Redriven> {
        // A message that is parked again meanwhile waits for the next redrive.
        let newest = sqlx::query_scalar!(
            r#"SELECT coalesce(max(position), 0) AS "newest!" FROM dead_letters"#
        )
        .fetch_one(&self.pool)
        .await
        .map_err(failed)?;
        let mut done = Redriven::default();
        let mut after = 0;
        for _ in 0..limit.get() {
            let next = self.redrive_next(after, newest, broker).await;
            let next =
                next.with_context(|| format!("published before the failure: {}", done.published))?;
            let Some(letter) = next else { break };
            after = letter.position;
            match letter.kept {
                Some(name) => done.kept.push(name),
                None => done.published += 1,
            }
        }
        Ok(done)
    }

    /// Publishes one dead letter in a transaction of its own. With one for all
    /// of them, a failure would restore the inbox records of messages that the
    /// broker already has, and the consumer would ignore those.
    async fn redrive_next<B: Broker>(
        &self,
        after: i64,
        newest: i64,
        broker: &B,
    ) -> anyhow::Result<Option<Handled>> {
        let mut tx = self.pool.begin().await.map_err(failed)?;
        allow_slow_broker(&mut tx).await?;
        // Two redrives at once would change the order.
        sqlx::query!("SELECT pg_advisory_xact_lock($1)", REDRIVE_LOCK)
            .execute(&mut *tx)
            .await
            .map_err(failed)?;
        let letter = sqlx::query!(
            "DELETE FROM dead_letters WHERE position = (
                 SELECT min(position) FROM dead_letters
                 WHERE consumer = $1 AND position > $2 AND position <= $3)
             RETURNING position, topic, body, source, event_id",
            CONSUMER,
            after,
            newest,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(failed)?;
        let Some(letter) = letter else {
            return Ok(None);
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
        let position = letter.position;
        let message = Message {
            topic: letter.topic,
            body: letter.body,
        };
        // The broker drops a message id that it has seen, so each publish needs
        // a new one.
        let id = format!("redrive-{}", Uuid::now_v7());
        let kept = match within(broker.publish(&id, &message)).await {
            Ok(()) => {
                tx.commit().await.map_err(failed)?;
                None
            }
            Err(failure) => {
                tx.rollback().await.map_err(failed)?;
                // The error does not show whether the broker is down.
                within(broker.check()).await?;
                let event = letter.event_id.as_deref().unwrap_or("unknown");
                warn!(
                    error_type = "broker",
                    error = &failure as &dyn Error,
                    dead_letter = position,
                    event_id = event,
                    "the broker refused a dead letter; it stays"
                );
                Some(format!("dead letter {position} (event {event})"))
            }
        };
        Ok(Some(Handled { position, kept }))
    }
}
