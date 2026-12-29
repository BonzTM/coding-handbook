import type { Pool } from "pg";
import { z } from "zod";
import type { Clock } from "../core/clock.js";
import type { WidgetProjection } from "../core/widget-projection.js";
import type {
  Attempt,
  EventKey,
  Inbox,
  InboxOutcome,
} from "../messaging/inbox.js";
import { PostgresProjection } from "./postgres-projection.js";
import { inTransaction } from "./transaction.js";

const attemptSchema = z.strictObject({ attempts: z.int().positive() });

export class PostgresInbox implements Inbox {
  readonly #pool: Pool;
  readonly #clock: Clock;

  readonly #check: () => Promise<void>;

  /** The check needs its own connection, or a full pool looks like an outage. */
  constructor(pool: Pool, clock: Clock, check: () => Promise<void>) {
    this.#pool = pool;
    this.#clock = clock;
    this.#check = check;
  }

  async beginAttempt(event: EventKey): Promise<Attempt> {
    const { rows } = await this.#pool.query<Record<string, unknown>>(
      `INSERT INTO inbox_events AS stored (consumer, source, event_id, attempts)
       VALUES ($1, $2, $3, 1)
       ON CONFLICT (consumer, source, event_id) DO UPDATE
       SET attempts = stored.attempts + 1 WHERE stored.applied_at IS NULL
       RETURNING attempts`,
      keyValues(event),
    );
    // The condition skips an applied event, so no row comes back.
    const [row] = rows;
    return row === undefined ? "applied" : attemptSchema.parse(row).attempts;
  }

  async takeBackAttempt(event: EventKey): Promise<void> {
    await this.#pool.query(
      `UPDATE inbox_events SET attempts = GREATEST(attempts - 1, 0)
       WHERE consumer = $1 AND source = $2 AND event_id = $3
         AND applied_at IS NULL`,
      keyValues(event),
    );
  }

  applyOnce(
    event: EventKey,
    effect: (projection: WidgetProjection) => Promise<void>,
    signal: AbortSignal,
  ): Promise<InboxOutcome> {
    return inTransaction(this.#pool, signal, async (client) => {
      // The row lock makes a concurrent duplicate wait for this transaction.
      const claim = await client.query(
        `UPDATE inbox_events SET applied_at = $4
         WHERE consumer = $1 AND source = $2 AND event_id = $3
           AND applied_at IS NULL`,
        [...keyValues(event), this.#clock.now()],
      );
      if (claim.rowCount === 0) return "duplicate";
      await effect(new PostgresProjection(client));
      return "applied";
    });
  }

  check(): Promise<void> {
    return this.#check();
  }
}

function keyValues({ consumer, source, id }: EventKey): string[] {
  return [consumer, source, id];
}
