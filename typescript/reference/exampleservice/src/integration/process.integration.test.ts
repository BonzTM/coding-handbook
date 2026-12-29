import { spawnSync } from "node:child_process";
import { Client } from "pg";
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";
import { DatabaseProxy } from "../testutil/database-proxy.js";
import { IdentityProvider } from "../testutil/identity-provider.js";
import { OtlpReceiver } from "../testutil/otlp-receiver.js";
import { startPostgres, type TestDatabase } from "../testutil/postgres.js";
import { ServiceProcess } from "../testutil/service-process.js";

const SERVICE_NAME = "integration-service";

let database: TestDatabase;
let provider: IdentityProvider;
let collector: OtlpReceiver;
let service: ServiceProcess;
let headers: Readonly<Record<string, string>>;

beforeAll(async () => {
  [database, provider, collector] = await Promise.all([
    startPostgres(),
    IdentityProvider.start(),
    OtlpReceiver.start(),
  ]);
  headers = {
    authorization: `Bearer ${await provider.sign()}`,
    "content-type": "application/json",
  };
});

afterAll(async () => {
  await Promise.all([database.stop(), provider.stop(), collector.stop()]);
});

beforeEach(async () => {
  service = await ServiceProcess.start({
    APP_ENV: "test",
    OTEL_SERVICE_NAME: SERVICE_NAME,
    DATABASE_URL: database.applicationUrl,
    AUTH_ISSUER: provider.issuer,
    AUTH_AUDIENCE: provider.audience,
    DRAIN_DELAY_MS: "1000",
    IN_FLIGHT_TIMEOUT_MS: "5000",
    OTEL_EXPORTER_OTLP_ENDPOINT: collector.endpoint,
    OTEL_EXPORTER_OTLP_PROTOCOL: "http/json",
  });
  await vi.waitFor(async () => {
    expect((await fetch(`${service.url}/readyz`)).status).toBe(200);
  }, 10_000);
});

afterEach(() => {
  service.kill();
});

const create = (name: string, signal?: AbortSignal) =>
  fetch(`${service.url}/widgets`, {
    method: "POST",
    headers: { ...headers, "idempotency-key": name },
    body: JSON.stringify({ name }),
    signal: signal ?? null,
  });

/** Holds a lock that blocks every insert, so a create stays in progress. */
async function blockInserts(): Promise<() => Promise<void>> {
  const client = new Client({ connectionString: database.adminUrl });
  await client.connect();
  await client.query("BEGIN; LOCK TABLE widgets IN SHARE MODE");
  return async () => {
    await client.query("ROLLBACK");
    await client.end();
  };
}

const waitForBlockedInsert = async () => {
  const client = new Client({ connectionString: database.adminUrl });
  await client.connect();
  await vi.waitFor(async () => {
    const { rowCount } = await client.query(
      "SELECT 1 FROM pg_stat_activity WHERE wait_event_type = 'Lock'",
    );
    expect(rowCount).toBe(1);
  }, 5_000);
  await client.end();
};

const countWidgets = async (name: string) => {
  const client = new Client({ connectionString: database.adminUrl });
  await client.connect();
  const result = await client.query("SELECT 1 FROM widgets WHERE name = $1", [
    name,
  ]);
  await client.end();
  return result.rowCount;
};

describe("the built service", () => {
  it("drains: serves new requests, finishes accepted work, then exits 0", async () => {
    const release = await blockInserts();
    const slow = create("drained");
    await waitForBlockedInsert();
    service.terminate();
    await service.logged("shutdown started");
    const probe = await fetch(`${service.url}/readyz`);
    const live = await fetch(`${service.url}/livez`);
    const during = await fetch(`${service.url}/widgets`, { headers });
    await release();

    expect(probe.status).toBe(503);
    expect(live.status).toBe(200);
    expect(during.status).toBe(200);
    expect((await slow).status).toBe(201);
    expect(await service.exitCode).toBe(0);
    expect(await countWidgets("drained")).toBe(1);
    expect(
      service.logs.filter(({ action }) => action === "widget.create"),
    ).toHaveLength(1);
  });

  it("rolls back when the client leaves, and accepts the retry", async () => {
    const release = await blockInserts();
    const client = new AbortController();
    const abandoned = create("abandoned", client.signal);
    await waitForBlockedInsert();
    client.abort();
    await expect(abandoned).rejects.toThrow();
    await release();
    const access = await service.logged("request completed");

    expect(access).toMatchObject({
      http_status: 499,
      code: "client_closed_request",
    });
    expect(await countWidgets("abandoned")).toBe(0);
    expect((await create("abandoned")).status).toBe(201);
  });

  it("survives the loss of every database connection", async () => {
    await create("before");
    const client = new Client({
      connectionString: database.adminUrl,
    });
    await client.connect();
    await client.query(
      `SELECT pg_terminate_backend(pid) FROM pg_stat_activity
       WHERE application_name = $1`,
      [SERVICE_NAME],
    );
    await client.end();
    await service.logged("idle database connection closed");

    expect((await create("after")).status).toBe(201);
  });

  it("keeps the data in a database or parser error out of logs and spans", async () => {
    const client = new Client({
      connectionString: database.adminUrl,
    });
    await client.connect();
    // Every insert now fails with a text that quotes the name.
    await client.query(
      "ALTER TABLE widgets ADD CONSTRAINT marked CHECK (name::date IS NOT NULL) NOT VALID",
    );
    const response = await create("marked-value");
    await client.query("ALTER TABLE widgets DROP CONSTRAINT marked");
    await client.end();
    const failure = await service.logged("request failed");
    const malformed = await fetch(`${service.url}/widgets`, {
      method: "POST",
      headers: { ...headers, "idempotency-key": "malformed" },
      body: "marked-value",
    });
    service.terminate();
    await service.exitCode;
    const traces = collector.received("/v1/traces");

    expect(response.status).toBe(503);
    expect(malformed.status).toBe(400);
    expect(failure.error_stack).toContain("22007");
    expect(traces).toContain('"error.type","value":{"stringValue":"22007"}');
    expect(JSON.stringify(service.logs)).not.toContain("marked-value");
    expect(traces).not.toContain("marked-value");
  });

  it("exports traces and metrics with the route template", async () => {
    await create("measured");
    await create("measured");
    const list = await fetch(`${service.url}/widgets?cursor=private-value`, {
      headers,
    });
    await fetch(`${service.url}/livez`);
    service.terminate();
    await service.exitCode;
    const metrics = collector.received("/v1/metrics");
    const traces = collector.received("/v1/traces");

    expect(list.headers.get("keep-alive")).toBe("timeout=120");
    expect(traces).toContain('"url.path","value":{"stringValue":"/widgets"}');
    expect(traces).not.toContain("private-value");
    expect(metrics).toContain('"outcome","value":{"stringValue":"replayed"}');
    expect(metrics).toContain("nodejs.eventloop.delay.p99");
    expect(metrics).toContain("http.server.request.duration");
    expect(metrics).toContain('"stringValue":"/widgets"');
    expect(metrics).not.toContain("/livez");
    expect(traces).toContain("db.system.name");
    expect(traces).toContain(`"stringValue":"${SERVICE_NAME}"`);
    const access = service.logs.find(({ http_route }) => http_route);
    expect(traces).toContain(String(access?.trace_id));
  });
});

describe("readiness under load", () => {
  let proxy: DatabaseProxy;
  let busy: ServiceProcess;

  const ready = async () => (await fetch(`${busy.url}/readyz`)).status;

  beforeEach(async () => {
    proxy = await DatabaseProxy.start(database.applicationUrl);
    busy = await ServiceProcess.start({
      APP_ENV: "test",
      DATABASE_URL: proxy.url,
      DATABASE_POOL_SIZE: "1",
      AUTH_ISSUER: provider.issuer,
      AUTH_AUDIENCE: provider.audience,
    });
    await vi.waitFor(async () => {
      expect(await ready()).toBe(200);
    }, 10_000);
  });

  afterEach(() => {
    busy.kill();
    proxy.stop();
  });

  it.each(["refuse", "silence"] as const)(
    "stays 200 with a full pool, and turns 503 when the database stops: %s",
    async (failure) => {
      const release = await blockInserts();
      // Each create waits for the lock, and the others wait for the connection.
      const load = Array.from({ length: 12 }, (_, index) =>
        fetch(`${busy.url}/widgets`, {
          method: "POST",
          headers: { ...headers, "idempotency-key": `load-${String(index)}` },
          body: JSON.stringify({ name: `load-${String(index)}` }),
        }).then(({ status }) => status),
      );
      await waitForBlockedInsert();
      const underLoad: number[] = [];
      const end = performance.now() + 2_200;
      while (performance.now() < end) {
        underLoad.push(await ready());
        await new Promise((resolve) => setTimeout(resolve, 200));
      }
      proxy[failure]();
      await vi.waitFor(async () => {
        expect(await ready()).toBe(503);
      }, 4_000);
      const live = await fetch(`${busy.url}/livez`);
      await release();

      expect(new Set(underLoad)).toEqual(new Set([200]));
      expect(live.status).toBe(200);
      expect(new Set(await Promise.all(load))).toEqual(new Set([503]));
    },
    20_000,
  );
});

describe("secure start", () => {
  it("exits when authentication is off outside development", () => {
    const result = spawnSync(process.execPath, ["dist/main.js"], {
      env: {
        PATH: process.env.PATH,
        AUTH_ENABLED: "false",
        DATABASE_URL: "postgres://app:secret-password@localhost/app",
      },
      encoding: "utf8",
      timeout: 10_000,
    });

    expect(result.status).toBe(1);
    expect(result.stderr).toContain("AUTH_ENABLED cannot be false");
    expect(result.stderr).not.toContain("secret-password");
  });
});
