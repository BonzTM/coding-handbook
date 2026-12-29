import type { Pool, PoolClient } from "pg";
import type { DeadLetter, DeadLetterStore } from "../messaging/dead-letters.js";

export class PostgresDeadLetterStore implements DeadLetterStore {
  readonly #database: Pool | PoolClient;

  /** Give it a client to write inside a transaction. */
  constructor(database: Pool | PoolClient) {
    this.#database = database;
  }

  async add(letter: DeadLetter): Promise<void> {
    await this.#database.query(
      `INSERT INTO dead_letters
         (consumer, message_id, body, class, reason, attempts, dead_lettered_at)
       VALUES ($1, $2, $3, $4, $5, $6, $7)
       ON CONFLICT (consumer, message_id) DO NOTHING`,
      [
        letter.consumer ?? null,
        letter.messageId,
        letter.body,
        letter.class,
        letter.reason,
        letter.attempts,
        letter.deadLetteredAt,
      ],
    );
  }
}
