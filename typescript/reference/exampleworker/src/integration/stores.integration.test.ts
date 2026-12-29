import { Pool } from "pg";
import {
  afterAll,
  afterEach,
  beforeAll,
  describe,
  expect,
  it,
  vi,
} from "vitest";
import { SystemClock, type Clock } from "../core/clock.js";
import { PostgresProjection } from "../db/postgres-projection.js";
import { FakeClock } from "../testutil/fake-clock.js";
import { WidgetProjector } from "../core/projector.js";
import type { WidgetProjection } from "../core/widget-projection.js";
import { DatabaseCheck } from "../db/database-check.js";
import { createPool } from "../db/pool.js";
import { PostgresInbox } from "../db/postgres-inbox.js";
import { addToOutbox, PostgresOutbox } from "../db/postgres-outbox.js";
import { inTransaction } from "../db/transaction.js";
import type { EventKey } from "../messaging/inbox.js";
import { MemoryBroker } from "../messaging/memory-broker.js";
import { OutboxRelay } from "../messaging/outbox.js";
import { Instruments } from "../telemetry/instruments.js";
import { createLogger } from "../telemetry/logger.js";
import { WIDGET_ID } from "../testutil/events.js";
import { LogCapture } from "../testutil/log-capture.js";
import { DatabaseProxy } from "../testutil/database-proxy.js";
import { startPostgres, type TestDatabase } from "../testutil/postgres.js";

const clock = new SystemClock();
const { signal } = new AbortController();
const identity = { service: "test", version: "1", environment: "test" };
const key: EventKey = { consumer: "projector", source: "/widgets", id: "1" };
const created = {
  kind: "created",
  tenantId: "tenant-1",
  widgetId: WIDGET_ID,
  name: "Meter",
  version: 1,
} as const;

let database: TestDatabase;
let pool: Pool;
let admin: Pool;
let check: DatabaseCheck;

const connect = (timeoutMs: number): Pool =>
  createPool({
    url: database.applicationUrl,
    applicationName: "integration",
    poolSize: 4,
    timeoutMs,
    onIdleError: () => undefined,
  });

beforeAll(async () => {
  database = await startPostgres();
  pool = connect(3_000);
  check = new DatabaseCheck({
    url: database.applicationUrl,
    applicationName: "integration-check",
    onIdleError: () => undefined,
  });
  admin = new Pool({ connectionString: database.adminUrl, max: 1 });
});

afterAll(async () => {
  await Promise.all([pool.end(), admin.end(), check.close()]);
  await database.stop();
});

afterEach(async () => {
  await admin.query(
    "TRUNCATE inbox_events, outbox_events, dead_letters, widget_projections",
  );
});

const count = async (table: "dead_letters" | "widget_projections") =>
  (await pool.query(`SELECT 1 FROM ${table}`)).rowCount;

const outbox = async () => {
  const { rows } = await pool.query<{ event_id: string; refusals: number }>(
    "SELECT event_id, refusals FROM outbox_events ORDER BY sequence",
  );
  return rows.map(({ event_id, refusals }) => [event_id, refusals]);
};

const createInbox = () => new PostgresInbox(pool, clock, () => check.run());

describe("DatabaseCheck", () => {
  it("answers while every connection of the pool is in use", async () => {
    const clients = await Promise.all(
      Array.from({ length: 4 }, () => pool.connect()),
    );
    const waiting = pool.query("SELECT 1");
    const started = performance.now();
    await createInbox().check();
    const elapsedMs = performance.now() - started;
    for (const client of clients) client.release();
    await waiting;

    expect(elapsedMs).toBeLessThan(500);
  });

  it.each(["refuse", "silence"] as const)(
    "rejects when the database stops: %s",
    async (failure) => {
      const proxy = await DatabaseProxy.start(database.applicationUrl);
      const own = new DatabaseCheck({
        url: proxy.url,
        applicationName: "check",
        onIdleError: () => undefined,
      });
      await own.run();
      proxy[failure]();
      await expect(own.run()).rejects.toThrow();
      proxy.restore();
      await vi.waitFor(() => own.run(), 5_000);
      await own.close();
      proxy.stop();
    },
    10_000,
  );
});

describe("PostgresInbox", () => {
  const project = (projection: WidgetProjection) =>
    new WidgetProjector().process(created, projection, signal);

  it("counts attempts until the event is applied", async () => {
    const inbox = createInbox();
    expect(await inbox.beginAttempt(key)).toBe(1);
    expect(await inbox.beginAttempt(key)).toBe(2);
    await inbox.takeBackAttempt(key);
    expect(await inbox.beginAttempt(key)).toBe(2);
    expect(await inbox.applyOnce(key, project, signal)).toBe("applied");

    expect(await inbox.beginAttempt(key)).toBe("applied");
    expect(await inbox.beginAttempt({ ...key, consumer: "search" })).toBe(1);
  });

  it("undoes the effect together with the mark", async () => {
    const inbox = createInbox();
    await inbox.beginAttempt(key);
    const failing = inbox.applyOnce(
      key,
      async (projection) => {
        await project(projection);
        throw new Error("the last step failed");
      },
      signal,
    );
    await expect(failing).rejects.toThrow("the last step failed");
    expect(await count("widget_projections")).toBe(0);
    expect(await inbox.beginAttempt(key)).toBe(2);
    await inbox.applyOnce(key, project, signal);

    expect(await count("widget_projections")).toBe(1);
  });

  it("applies two deliveries at the same time once", async () => {
    const inbox = createInbox();
    await inbox.beginAttempt(key);
    const effect = vi.fn(project);
    const outcomes = await Promise.all([
      inbox.applyOnce(key, effect, signal),
      inbox.applyOnce(key, effect, signal),
    ]);

    expect(outcomes.toSorted()).toEqual(["applied", "duplicate"]);
    expect(effect).toHaveBeenCalledTimes(1);
  });

  it("keeps the newer of two first events at the same time", async () => {
    const save = (version: number, before: () => Promise<unknown>) =>
      inTransaction(pool, signal, async (client) => {
        const projection = new PostgresProjection(client);
        const widget = { name: "Meter", deleted: false, version };
        await projection.save("tenant-1", WIDGET_ID, widget);
        await before();
      });
    const newerSaved = Promise.withResolvers<undefined>();
    const olderWaits = Promise.withResolvers<undefined>();
    const newer = save(5, () => {
      newerSaved.resolve(undefined);
      return olderWaits.promise;
    });
    await newerSaved.promise;
    const older = save(4, () => Promise.resolve());
    await vi.waitFor(async () => {
      const { rowCount } = await pool.query(
        "SELECT 1 FROM pg_stat_activity WHERE wait_event_type = 'Lock'",
      );
      expect(rowCount).toBe(1);
    }, 900);
    olderWaits.resolve(undefined);
    await Promise.all([newer, older]);
    const { rows } = await pool.query("SELECT version FROM widget_projections");

    expect(rows).toEqual([{ version: 5 }]);
  });

  it("keeps a newer version when an older event arrives late", async () => {
    const inbox = createInbox();
    const projector = new WidgetProjector();
    for (const [id, version] of [
      ["new", 5],
      ["old", 4],
    ] as const) {
      await inbox.beginAttempt({ ...key, id });
      await inbox.applyOnce(
        { ...key, id },
        (projection) =>
          projector.process({ ...created, version }, projection, signal),
        signal,
      );
    }
    const { rows } = await pool.query("SELECT version FROM widget_projections");

    expect(rows).toEqual([{ version: 5 }]);
  });
});

describe("PostgresOutbox", () => {
  const add = (...ids: readonly string[]) =>
    inTransaction(pool, signal, async (client) => {
      for (const id of ids) {
        const message = {
          messageId: id,
          id,
          type: "test",
          subject: "widget-1",
          body: id,
        };
        await addToOutbox(client, message);
      }
    });

  function createRelay(
    database: Pool,
    publish: () => Promise<void>,
    time: Clock = clock,
  ) {
    const broker = new MemoryBroker(clock);
    const spy = vi.spyOn(broker, "publish").mockImplementation(publish);
    const relay = new OutboxRelay({
      pollIntervalMs: 1_000,
      batchSize: 10,
      store: new PostgresOutbox(database, clock),
      broker,
      clock: time,
      random: () => 0,
      instruments: new Instruments(),
      logger: createLogger(identity, "error", new LogCapture()),
    });
    return { relay, published: () => spy.mock.calls.map(([{ id }]) => id) };
  }

  it("keeps its marks and counts when a publish is slower than the pool allows", async () => {
    const strict = connect(500);
    let calls = 0;
    const { relay } = createRelay(strict, async () => {
      calls += 1;
      if (calls === 1) return;
      await new Promise((resolve) => setTimeout(resolve, 900));
      throw new Error("message too large");
    });
    await add("fast", "slow", "later");
    await relay.publishBatch(signal);
    await strict.end();

    expect(await outbox()).toEqual([
      ["slow", 1],
      ["later", 0],
    ]);
  });

  it("commits what it published when the batch reaches its limit", async () => {
    const time = new FakeClock(new Date("2026-08-08T12:00:00Z"));
    const { relay, published } = createRelay(
      pool,
      () => {
        time.advance(6_000);
        return Promise.resolve();
      },
      time,
    );
    await add("one", "two", "three");
    await relay.publishBatch(signal);
    expect(await outbox()).toEqual([["three", 0]]);
    await relay.publishBatch(signal);

    expect(published()).toEqual(["one", "two", "three"]);
  });

  it("commits what it published when the worker stops", async () => {
    const stop = new AbortController();
    const { relay, published } = createRelay(pool, () => {
      stop.abort(new Error("stopping"));
      return Promise.resolve();
    });
    await add("one", "two");
    await relay.publishBatch(stop.signal);

    expect(published()).toEqual(["one"]);
    expect(await outbox()).toEqual([["two", 0]]);
  });

  it("dead-letters a row that the broker refuses five times", async () => {
    const { relay, published } = createRelay(pool, () =>
      published().at(-1) === "bad"
        ? Promise.reject(new Error("message too large"))
        : Promise.resolve(),
    );
    await add("bad", "good");
    for (let batch = 0; batch < 5; batch += 1) await relay.publishBatch(signal);

    expect(published()).toEqual(["bad", "bad", "bad", "bad", "bad", "good"]);
    expect(await count("dead_letters")).toBe(1);
    expect(await outbox()).toEqual([]);
  });

  it("lets one relay work at a time", async () => {
    const gate = Promise.withResolvers<undefined>();
    const first = createRelay(pool, () => gate.promise);
    const second = createRelay(pool, () => Promise.resolve());
    await add("one");
    const running = first.relay.publishBatch(signal);
    await vi.waitFor(() => {
      expect(first.published()).toEqual(["one"]);
    });
    await second.relay.publishBatch(signal);

    expect(second.published()).toEqual([]);
    gate.resolve(undefined);
    await running;
    expect(await outbox()).toEqual([]);
  });
});
