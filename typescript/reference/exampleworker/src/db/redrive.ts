import type { Logger } from "pino";
import type { Pool, PoolClient } from "pg";
import { z } from "zod";
import { parseCloudEvent, type CloudEvent } from "../messaging/cloud-event.js";
import { eventFields } from "../messaging/event-fields.js";
import { errorFields } from "../telemetry/logger.js";
import { addToOutbox } from "./postgres-outbox.js";
import { inTransaction } from "./transaction.js";

const letterSchema = z.strictObject({
  sequence: z.string(),
  consumer: z.string().nullable(),
  body: z.string(),
});

type Letter = z.output<typeof letterSchema>;

export type RedriveOptions = Readonly<{
  pool: Pool;
  /** Its letters, and the ones of the outbox, which have no consumer. */
  consumer: string;
  limit: number;
  createMessageId: () => string;
  logger: Logger;
  signal: AbortSignal;
}>;

export type RedriveResult = Readonly<{ redriven: number; unreadable: number }>;

/**
 * Moves dead letters back into the outbox, oldest first. Each one has its own
 * transaction, so an error keeps what is done, and the next run continues.
 */
export async function redrive(options: RedriveOptions): Promise<RedriveResult> {
  const { limit, pool, signal } = options;
  const result = { redriven: 0, unreadable: 0 };
  // A message that fails again returns as a newer letter. It waits for the next
  // run, or this one would never end.
  const last = await newestSequence(pool);
  let after = "0";
  while (result.redriven < limit) {
    const step = await inTransaction(pool, signal, (client) =>
      redriveNext(client, options, after, last),
    );
    if (step === undefined) break;
    after = step.sequence;
    result[step.outcome] += 1;
  }
  return result;
}

async function redriveNext(
  client: PoolClient,
  options: RedriveOptions,
  after: string,
  last: string,
) {
  const { consumer, createMessageId, logger } = options;
  // One redrive at a time. Two would change the order.
  await client.query(
    "SELECT pg_advisory_xact_lock(hashtextextended('redrive', 0))",
  );
  const letter = await findNext(client, consumer, after, last);
  if (letter === undefined) return undefined;
  const { sequence } = letter;
  const event = readEvent(letter, logger);
  if (event === undefined) return { sequence, outcome: "unreadable" } as const;
  if (letter.consumer !== null) {
    await resetAttempts(client, letter.consumer, event);
  }
  await addToOutbox(client, {
    // The broker would drop the ID of the first publish as a duplicate.
    messageId: createMessageId(),
    id: event.id,
    type: event.type,
    subject: event.subject,
    body: letter.body,
  });
  await client.query("DELETE FROM dead_letters WHERE sequence = $1", [
    sequence,
  ]);
  logger.info(eventFields(event), "dead letter redriven");
  return { sequence, outcome: "redriven" } as const;
}

async function newestSequence(pool: Pool): Promise<string> {
  const { rows } = await pool.query<Record<string, unknown>>(
    "SELECT COALESCE(max(sequence), 0) AS newest FROM dead_letters",
  );
  return z.strictObject({ newest: z.string() }).parse(rows[0]).newest;
}

async function findNext(
  client: PoolClient,
  consumer: string,
  after: string,
  last: string,
): Promise<Letter | undefined> {
  const { rows } = await client.query<Record<string, unknown>>(
    `SELECT sequence, consumer, body FROM dead_letters
     WHERE (consumer = $1 OR consumer IS NULL)
       AND sequence > $2 AND sequence <= $3
     ORDER BY sequence LIMIT 1`,
    [consumer, after, last],
  );
  return letterSchema.optional().parse(rows[0]);
}

/** Another consumer that applied the event keeps its row. */
async function resetAttempts(
  client: PoolClient,
  consumer: string,
  { source, id }: CloudEvent,
): Promise<void> {
  await client.query(
    `UPDATE inbox_events SET attempts = 0
     WHERE consumer = $1 AND source = $2 AND event_id = $3
       AND applied_at IS NULL`,
    [consumer, source, id],
  );
}

function readEvent(
  { body, sequence }: Letter,
  logger: Logger,
): CloudEvent | undefined {
  try {
    return parseCloudEvent(body);
  } catch (error: unknown) {
    // Nobody can publish it without a type and a subject. An operator decides.
    logger.warn({ ...errorFields(error), sequence }, "dead letter unreadable");
    return undefined;
  }
}
