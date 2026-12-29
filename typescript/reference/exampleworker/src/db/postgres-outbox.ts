import type { Pool, PoolClient } from "pg";
import { z } from "zod";
import type { Clock } from "../core/clock.js";
import type { OutgoingMessage } from "../messaging/broker.js";
import type { OutboxBatch, OutboxStore } from "../messaging/outbox.js";
import { MAX_ATTEMPTS } from "../messaging/retry-policy.js";
import { PostgresDeadLetterStore } from "./postgres-dead-letters.js";
import { inTransaction } from "./transaction.js";

const messageSchema = z.strictObject({
  messageId: z.string(),
  id: z.string(),
  type: z.string(),
  subject: z.string(),
  body: z.string(),
});
const lockSchema = z.strictObject({ locked: z.boolean() });
const refusalSchema = z.strictObject({ refusals: z.int().positive() });

/** A started batch commits what it published, also when the relay stops. */
const NEVER = new AbortController().signal;

/** Call it in the transaction of the change, after you locked the entity row. */
export async function addToOutbox(
  client: PoolClient,
  message: OutgoingMessage,
): Promise<void> {
  await client.query(
    `INSERT INTO outbox_events
       (message_id, event_id, event_type, event_subject, body)
     VALUES ($1, $2, $3, $4, $5)`,
    [
      message.messageId,
      message.id,
      message.type,
      message.subject,
      message.body,
    ],
  );
}

export class PostgresOutbox implements OutboxStore {
  readonly #pool: Pool;
  readonly #clock: Clock;

  constructor(pool: Pool, clock: Clock) {
    this.#pool = pool;
    this.#clock = clock;
  }

  withBatch<T>(
    limit: number,
    work: (batch: OutboxBatch) => Promise<T>,
  ): Promise<T | undefined> {
    return inTransaction(this.#pool, NEVER, async (client) => {
      // The limit of the pool is shorter than one publish and its check. Without
      // this line, PostgreSQL ends the session of a slow publish and undoes the
      // marks and the counts of the batch.
      await client.query(
        "SET LOCAL idle_in_transaction_session_timeout = '15s'",
      );
      const lock = await client.query<Record<string, unknown>>(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('outbox', 0)) AS locked",
      );
      if (!lockSchema.parse(lock.rows[0]).locked) return undefined;
      const { rows } = await client.query<Record<string, unknown>>(
        `SELECT message_id AS "messageId", event_id AS id, event_type AS type, event_subject AS subject, body
         FROM outbox_events ORDER BY sequence LIMIT $1`,
        [limit],
      );
      return work(this.#batch(client, z.array(messageSchema).parse(rows)));
    });
  }

  #batch(
    client: PoolClient,
    messages: readonly OutgoingMessage[],
  ): OutboxBatch {
    const remove = async ({ messageId }: OutgoingMessage): Promise<void> => {
      await client.query("DELETE FROM outbox_events WHERE message_id = $1", [
        messageId,
      ]);
    };
    return {
      messages,
      markSent: remove,
      countRefusal: async ({ messageId }) => {
        const { rows } = await client.query<Record<string, unknown>>(
          `UPDATE outbox_events SET refusals = refusals + 1
           WHERE message_id = $1 RETURNING refusals`,
          [messageId],
        );
        return refusalSchema.parse(rows[0]).refusals;
      },
      moveToDeadLetters: async (message, reason) => {
        await new PostgresDeadLetterStore(client).add({
          consumer: undefined,
          messageId: message.messageId,
          body: message.body,
          class: "exhausted",
          reason,
          attempts: MAX_ATTEMPTS,
          deadLetteredAt: this.#clock.now(),
        });
        await remove(message);
      },
    };
  }
}
