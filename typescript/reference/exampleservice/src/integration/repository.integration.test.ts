import { randomUUIDv7 } from "node:crypto";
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
import { deadlineExceeded } from "../core/errors.js";
import type {
  IdempotencyClaim,
  OperationOptions,
} from "../core/widget-repository.js";
import { parseWidgetId } from "../core/widget-id.js";
import type { Widget } from "../core/widget.js";
import { createPool } from "../db/pool.js";
import { PostgresWidgetRepository } from "../db/postgres-widget-repository.js";
import {
  migrate,
  startPostgres,
  type TestDatabase,
} from "../testutil/postgres.js";

const NOW = new Date("2026-08-08T12:00:00.000Z");
const HOUR_MS = 3_600_000;
const options = { signal: new AbortController().signal };

let database: TestDatabase;
let pool: Pool;
let admin: Pool;
let repository: PostgresWidgetRepository;

beforeAll(async () => {
  database = await startPostgres();
  pool = createPool({
    url: database.applicationUrl,
    applicationName: "integration",
    poolSize: 4,
    timeoutMs: 5_000,
    onIdleError: () => undefined,
  });
  admin = new Pool({ connectionString: database.adminUrl, max: 1 });
  repository = new PostgresWidgetRepository(pool);
});

afterEach(async () => {
  await admin.query("TRUNCATE idempotency_records, widgets");
});

afterAll(async () => {
  await Promise.all([pool.end(), admin.end()]);
  await database.stop();
});

const widget = (name: string, createdAt = NOW) => ({
  id: parseWidgetId(randomUUIDv7()),
  name,
  description: null,
  createdAt,
});

const claim = (
  key: string,
  overrides: Partial<IdempotencyClaim> = {},
): IdempotencyClaim => ({
  subject: "user-1",
  key,
  fingerprint: `${key}-fingerprint`,
  now: NOW,
  expiresAt: new Date(NOW.getTime() + 24 * HOUR_MS),
  ...overrides,
});

const respond = (created: Widget) => ({ status: 201, body: created.id });

const create = (name: string, key: string, tenant = "tenant-1") =>
  repository.create(tenant, widget(name), claim(key), respond, options);

describe("widgets", () => {
  it("round-trips instants and isolates tenants", async () => {
    const input = widget("Meter");
    await repository.create("tenant-1", input, claim("a"), respond, options);

    expect(await repository.get("tenant-1", input.id, options)).toEqual({
      ...input,
      updatedAt: NOW,
      version: 1,
    });
    expect(await repository.get("tenant-2", input.id, options)).toBeUndefined();
  });

  it("pages in a stable order", async () => {
    const at = (ms: number) => new Date(NOW.getTime() + ms);
    for (const [index, name] of ["one", "two", "three"].entries()) {
      const input = widget(name, at(index));
      await repository.create("tenant-1", input, claim(name), respond, options);
    }
    const first = await repository.list("tenant-1", undefined, 2, options);
    const rest = await repository.list("tenant-1", first.at(-1), 2, options);

    expect(first.map(({ name }) => name)).toEqual(["one", "two"]);
    expect(rest.map(({ name }) => name)).toEqual(["three"]);
  });

  it("tells a stale version from an absent widget", async () => {
    const input = widget("Meter");
    await repository.create("tenant-1", input, claim("a"), respond, options);
    const update = (id: string, expectedVersion: number) =>
      repository.update(
        "tenant-1",
        parseWidgetId(id),
        { name: "Gauge", description: null, expectedVersion, updatedAt: NOW },
        options,
      );

    await expect(update(input.id, 9)).rejects.toMatchObject({
      code: "version_conflict",
    });
    await expect(update(randomUUIDv7(), 1)).rejects.toMatchObject({
      code: "not_found",
    });
    await expect(update(input.id, 1)).resolves.toMatchObject({ version: 2 });
  });

  it("treats SQL in a value as data", async () => {
    const name = "x'); DROP TABLE widgets; --";
    await create(name, "a");

    expect(
      await repository.list("tenant-1", undefined, 5, options),
    ).toMatchObject([{ name }]);
  });
});

describe("a deadline that passes during a statement", () => {
  const reason = deadlineExceeded();

  /** Aborts while the statement waits for the table. Then lets it finish. */
  async function abortWhileBlocked<T>(
    work: (late: OperationOptions) => Promise<T>,
  ): Promise<T> {
    const deadline = new AbortController();
    const blocker = await admin.connect();
    let pending: Promise<T>;
    try {
      await blocker.query("BEGIN");
      await blocker.query("LOCK TABLE widgets IN ACCESS EXCLUSIVE MODE");
      pending = work({ signal: deadline.signal });
      // It can reject before the wait below ends.
      pending.catch(() => undefined);
      await vi.waitFor(async () => {
        const blocked = await pool.query(
          `SELECT 1 FROM pg_stat_activity
           WHERE wait_event_type = 'Lock' AND application_name = 'integration'`,
        );
        expect(blocked.rowCount).toBe(1);
      }, 2_000);
      deadline.abort(reason);
    } finally {
      await blocker.query("ROLLBACK");
      blocker.release();
    }
    return pending;
  }

  it("fails a read", async () => {
    const input = widget("Meter");
    await repository.create("tenant-1", input, claim("a"), respond, options);

    await expect(
      abortWhileBlocked((late) => repository.get("tenant-1", input.id, late)),
    ).rejects.toBe(reason);
    await expect(
      abortWhileBlocked((late) =>
        repository.list("tenant-1", undefined, 5, late),
      ),
    ).rejects.toBe(reason);
  });

  it("reports a write that committed", async () => {
    const input = widget("Meter");
    await repository.create("tenant-1", input, claim("a"), respond, options);
    const change = {
      name: "Gauge",
      description: null,
      expectedVersion: 1,
      updatedAt: NOW,
    };

    await expect(
      abortWhileBlocked((late) =>
        repository.update("tenant-1", input.id, change, late),
      ),
    ).resolves.toMatchObject({ version: 2 });
  });
});

describe("a lost connection", () => {
  /** Ends the connection that waits for a lock, like a crash or a failover. */
  async function whileBlocked<T>(lock: string, work: () => Promise<T>) {
    const blocker = await pool.connect();
    try {
      await blocker.query("BEGIN");
      await blocker.query(lock);
      const pending = work();
      // It can reject before the wait below ends.
      pending.catch(() => undefined);
      await vi.waitFor(async () => {
        // Not the blocker: a transaction sees one snapshot of the activity.
        const killed = await pool.query(
          `SELECT pg_terminate_backend(pid) FROM pg_stat_activity
           WHERE wait_event_type = 'Lock' AND application_name = 'integration'`,
        );
        expect(killed.rowCount).toBe(1);
      }, 900);
      return await pending;
    } finally {
      await blocker.query("ROLLBACK");
      blocker.release();
    }
  }

  it("leaves the result of a single statement unknown", async () => {
    const input = widget("Meter");
    await repository.create("tenant-1", input, claim("a"), respond, options);

    await expect(
      whileBlocked("SELECT 1 FROM widgets FOR UPDATE", () =>
        repository.delete("tenant-1", input.id, options),
      ),
    ).rejects.toMatchObject({
      code: "dependency_unavailable",
      outcomeUnknown: true,
    });
  });

  it("proves that a transaction did not commit", async () => {
    await expect(
      whileBlocked("LOCK TABLE widgets IN SHARE MODE", () =>
        create("Meter", "a"),
      ),
    ).rejects.toMatchObject({
      code: "dependency_unavailable",
      outcomeUnknown: false,
    });
  });
});

it.each([
  "CREATE TABLE extra (id integer)",
  "ALTER TABLE widgets ADD COLUMN extra integer",
  "DROP TABLE widgets",
])("refuses a schema change by the application user: %s", async (sql) => {
  await expect(pool.query(sql)).rejects.toMatchObject({ code: "42501" });
});

it("tells the application user that it cannot migrate", async () => {
  await expect(migrate(database.applicationUrl)).rejects.toMatchObject({
    code: 1,
    stderr: expect.stringContaining(
      "the user app cannot change the schema",
    ) as unknown,
  });
});

it("never falls back to a connection without TLS", async () => {
  const strict = createPool({
    url: `${database.applicationUrl}?sslmode=verify-full`,
    applicationName: "strict",
    poolSize: 1,
    timeoutMs: 2_000,
    onIdleError: () => undefined,
  });

  await expect(strict.query("SELECT 1")).rejects.toThrow(
    "does not support SSL",
  );
  await strict.end();
});

describe("idempotency", () => {
  it("returns the stored response and creates one widget", async () => {
    const first = await create("Meter", "a");
    const replay = await create("Meter", "a");

    expect(replay).toEqual({ response: first.response, created: undefined });
    expect(
      await repository.list("tenant-1", undefined, 5, options),
    ).toHaveLength(1);
  });

  it("answers a concurrent duplicate with a conflict", async () => {
    const results = await Promise.allSettled(
      ["Meter", "Meter", "Meter"].map((name) => create(name, "a")),
    );
    const rejected = results.filter(({ status }) => status === "rejected");

    expect(
      await repository.list("tenant-1", undefined, 5, options),
    ).toHaveLength(1);
    for (const result of rejected) {
      expect(result).toMatchObject({
        reason: { code: "idempotency_in_progress" },
      });
    }
    await expect(create("Meter", "a")).resolves.toMatchObject({
      created: undefined,
    });
  });

  it("reports a key that another transaction holds", async () => {
    const holder = await pool.connect();
    try {
      await holder.query("BEGIN");
      await holder.query(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        [JSON.stringify(["tenant-1", "user-1", "widget.create", "a"])],
      );
      await expect(create("Meter", "a")).rejects.toMatchObject({
        code: "idempotency_in_progress",
      });
    } finally {
      await holder.query("ROLLBACK");
      holder.release();
    }
    await expect(create("Meter", "a")).resolves.toMatchObject({
      created: { name: "Meter" },
    });
  });

  it("frees the key when the write fails or is cancelled", async () => {
    await create("Meter", "a");
    await expect(create("Meter", "b")).rejects.toMatchObject({
      code: "widget_name_taken",
    });
    const cancelled = new AbortController();
    const interrupted = repository.create(
      "tenant-1",
      widget("Gauge"),
      claim("b"),
      (created) => {
        cancelled.abort(new Error("client left"));
        return respond(created);
      },
      { signal: cancelled.signal },
    );

    await expect(interrupted).rejects.toThrow("client left");
    await expect(create("Gauge", "b")).resolves.toMatchObject({
      created: { name: "Gauge" },
    });
  });

  it("reuses an expired key and purges in batches", async () => {
    await create("one", "a");
    await create("two", "b");
    const later = new Date(NOW.getTime() + 25 * HOUR_MS);
    const reused = await repository.create(
      "tenant-1",
      widget("three"),
      claim("a", {
        now: later,
        expiresAt: new Date(later.getTime() + HOUR_MS),
      }),
      respond,
      options,
    );

    expect(reused.created?.name).toBe("three");
    expect(await repository.purgeExpiredRecords(later, 10)).toBe(1);
    expect(await repository.purgeExpiredRecords(later, 10)).toBe(0);
  });
});
