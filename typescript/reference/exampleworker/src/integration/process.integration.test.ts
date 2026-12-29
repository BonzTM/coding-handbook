import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  expect,
  it,
  vi,
} from "vitest";
import { DatabaseProxy } from "../testutil/database-proxy.js";
import { startPostgres, type TestDatabase } from "../testutil/postgres.js";
import { OtlpReceiver } from "../testutil/otlp-receiver.js";
import { ServiceProcess } from "../testutil/service-process.js";

let worker: ServiceProcess;
let collector: OtlpReceiver;
let database: TestDatabase;

beforeAll(async () => {
  database = await startPostgres();
});

afterAll(() => database.stop());

beforeEach(async () => {
  collector = await OtlpReceiver.start();
  worker = await ServiceProcess.start({
    APP_ENV: "test",
    DATABASE_URL: database.applicationUrl,
    DRAIN_DELAY_MS: "1000",
    OTEL_EXPORTER_OTLP_ENDPOINT: collector.endpoint,
    OTEL_EXPORTER_OTLP_PROTOCOL: "http/json",
  });
});

afterEach(async () => {
  worker.kill();
  await collector.stop();
});

const probe = async (path: string) =>
  (await fetch(`${worker.url}${path}`)).status;

it("answers the probes, drains on SIGTERM and exits 0", async () => {
  const live = await fetch(`${worker.url}/livez`);
  expect(live.status).toBe(200);
  expect(live.headers.get("keep-alive")).toBe("timeout=120");
  expect(await probe("/readyz")).toBe(200);
  expect(await probe("/metrics")).toBe(404);
  worker.terminate();
  await worker.logged("shutdown started");

  expect(await probe("/readyz")).toBe(503);
  expect(await probe("/livez")).toBe(200);
  expect(await worker.exitCode).toBe(0);
});

it("notices an outage of the database without a message", async () => {
  const proxy = await DatabaseProxy.start(database.applicationUrl);
  const idle = await ServiceProcess.start({
    APP_ENV: "test",
    DATABASE_URL: proxy.url,
    // The relay must not find the outage first.
    OUTBOX_POLL_INTERVAL_MS: "60000",
  });
  const waitFor = (status: number) =>
    vi.waitFor(async () => {
      expect((await fetch(`${idle.url}/readyz`)).status).toBe(status);
    }, 5_000);
  try {
    await waitFor(200);
    proxy.refuse();
    await waitFor(503);
    expect((await fetch(`${idle.url}/livez`)).status).toBe(200);
    proxy.restore();
    await waitFor(200);
  } finally {
    idle.kill();
    proxy.stop();
  }
}, 20_000);
