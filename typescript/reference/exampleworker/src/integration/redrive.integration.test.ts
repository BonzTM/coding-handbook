import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { promisify } from "node:util";
import { Pool } from "pg";
import { afterAll, afterEach, beforeAll, expect, it, vi } from "vitest";
import { SystemClock } from "../core/clock.js";
import { WidgetProjector } from "../core/projector.js";
import { PostgresDeadLetterStore } from "../db/postgres-dead-letters.js";
import { PostgresInbox } from "../db/postgres-inbox.js";
import { PostgresOutbox } from "../db/postgres-outbox.js";
import { redrive } from "../db/redrive.js";
import { CONSUMER_NAME } from "../messaging/consumer-name.js";
import { Consumer } from "../messaging/consumer.js";
import { MemoryBroker } from "../messaging/memory-broker.js";
import { OutboxRelay } from "../messaging/outbox.js";
import { Instruments } from "../telemetry/instruments.js";
import { createLogger } from "../telemetry/logger.js";
import { buildEvent } from "../testutil/events.js";
import { LogCapture } from "../testutil/log-capture.js";
import { startPostgres, type TestDatabase } from "../testutil/postgres.js";

const clock = new SystemClock();
const { signal } = new AbortController();
const identity = { service: "test", version: "1", environment: "test" };
const logger = createLogger(identity, "error", new LogCapture());

let database: TestDatabase;
let pool: Pool;
let admin: Pool;

beforeAll(async () => {
  database = await startPostgres();
  pool = new Pool({ connectionString: database.applicationUrl });
  admin = new Pool({ connectionString: database.adminUrl, max: 1 });
});

afterAll(async () => {
  await Promise.all([pool.end(), admin.end()]);
  await database.stop();
});

afterEach(async () => {
  await admin.query(
    "TRUNCATE inbox_events, outbox_events, dead_letters, widget_projections",
  );
});

type TestEvent = ReturnType<typeof buildEvent>;

const inbox = () => new PostgresInbox(pool, clock, () => Promise.resolve());

const keyOf = (event: TestEvent, consumer = CONSUMER_NAME) => ({
  consumer,
  source: event.source,
  id: event.id,
});

/** Stores a letter with the five counted attempts of an exhausted event. */
async function bury(event: TestEvent, consumer: string | undefined) {
  if (consumer !== undefined) {
    for (let attempt = 0; attempt < 5; attempt += 1) {
      await inbox().beginAttempt(keyOf(event, consumer));
    }
  }
  await new PostgresDeadLetterStore(pool).add({
    consumer,
    messageId: event.id,
    body: JSON.stringify(event),
    class: "exhausted",
    reason: "Error 40P01",
    attempts: 5,
    deadLetteredAt: clock.now(),
  });
}

const run = (overrides: Partial<Parameters<typeof redrive>[0]> = {}) =>
  redrive({
    pool,
    consumer: CONSUMER_NAME,
    limit: 100,
    createMessageId: randomUUID,
    logger,
    signal,
    ...overrides,
  });

async function outbox() {
  const { rows } = await pool.query<{ event_id: string; message_id: string }>(
    "SELECT event_id, message_id FROM outbox_events ORDER BY sequence",
  );
  return rows;
}

const countLetters = async () =>
  (await pool.query("SELECT 1 FROM dead_letters")).rowCount;

it("redrives oldest first, with new message IDs, up to the limit", async () => {
  const events = [buildEvent(), buildEvent(), buildEvent()];
  for (const event of events) await bury(event, CONSUMER_NAME);

  expect(await run({ limit: 2 })).toEqual({ redriven: 2, unreadable: 0 });
  const rows = await outbox();
  expect(rows.map(({ event_id }) => event_id)).toEqual(
    events.slice(0, 2).map(({ id }) => id),
  );
  for (const { event_id, message_id } of rows) {
    expect(message_id).not.toBe(event_id);
  }
  expect(await countLetters()).toBe(1);
});

it("keeps what is done when the second message fails, and continues", async () => {
  const events = [buildEvent(), buildEvent(), buildEvent()];
  for (const event of events) await bury(event, CONSUMER_NAME);
  // The second insert breaks the unique message ID.
  await expect(run({ createMessageId: () => "same" })).rejects.toMatchObject({
    code: "23505",
  });
  expect(await outbox()).toHaveLength(1);
  expect(await countLetters()).toBe(2);

  await run();
  expect((await outbox()).map(({ event_id }) => event_id)).toEqual(
    events.map(({ id }) => id),
  );
  expect(await countLetters()).toBe(0);
});

it("resets only the attempts of its own consumer", async () => {
  const event = buildEvent();
  await bury(event, CONSUMER_NAME);
  await bury(event, "widget-search");
  await run();

  expect(await inbox().beginAttempt(keyOf(event))).toBe(1);
  expect(await inbox().beginAttempt(keyOf(event, "widget-search"))).toBe(6);
  expect(await countLetters()).toBe(1);
});

it("also redrives an outbox row, and leaves a letter that nobody can read", async () => {
  const refused = buildEvent();
  await new PostgresDeadLetterStore(pool).add({
    consumer: CONSUMER_NAME,
    messageId: "broken",
    body: "not json",
    class: "invalid",
    reason: "SyntaxError",
    attempts: 0,
    deadLetteredAt: clock.now(),
  });
  await bury(refused, undefined);

  expect(await run()).toEqual({ redriven: 1, unreadable: 1 });
  expect(await outbox()).toMatchObject([{ event_id: refused.id }]);
  expect(await countLetters()).toBe(1);
});

it("applies a redriven event once in the consumer that failed", async () => {
  const event = buildEvent();
  const broker = new MemoryBroker(clock);
  const stop = new AbortController();
  const shared = {
    broker,
    clock,
    random: Math.random,
    instruments: new Instruments(),
    logger,
  };
  const consumer = new Consumer({
    ...shared,
    name: CONSUMER_NAME,
    concurrency: 1,
    processor: new WidgetProjector(),
    inbox: inbox(),
    deadLetters: new PostgresDeadLetterStore(pool),
  });
  // The first publish. The broker remembers its message ID.
  const { id, type, subject } = event;
  const first = { messageId: id, id, type, subject, body: "" };
  await broker.publish(first, signal);
  for await (const delivery of broker.subscribe(signal)) {
    await delivery.ack();
    break;
  }
  await bury(event, CONSUMER_NAME);
  const running = consumer.run({ intake: stop.signal, attempts: signal });
  await run();
  await new OutboxRelay({
    ...shared,
    pollIntervalMs: 1_000,
    batchSize: 10,
    store: new PostgresOutbox(pool, clock),
  }).publishBatch(signal);
  await vi.waitFor(async () => {
    const { rowCount } = await pool.query("SELECT 1 FROM widget_projections");
    expect(rowCount).toBe(1);
  }, 5_000);
  stop.abort();
  await running;

  expect(await inbox().beginAttempt(keyOf(event))).toBe("applied");
});

it("runs as a command", async () => {
  await bury(buildEvent(), CONSUMER_NAME);
  await bury(buildEvent(), CONSUMER_NAME);
  const command = (...args: readonly string[]) =>
    promisify(execFile)(process.execPath, ["dist/redrive.js", ...args], {
      env: { APP_ENV: "test", DATABASE_URL: database.applicationUrl },
      timeout: 20_000,
    });
  const { stdout } = await command("1");

  expect(stdout).toContain('"redriven":1');
  expect(await countLetters()).toBe(1);
  await expect(command("many")).rejects.toMatchObject({
    code: 1,
    stderr: "redrive failed: the limit is not a number\n",
  });
});
