import type { StartedPostgreSqlContainer } from "@testcontainers/postgresql";
import { afterAll, afterEach, beforeAll, beforeEach, expect, it } from "vitest";
import { startPostgres } from "../testutil/postgres.js";
import { OtlpReceiver } from "../testutil/otlp-receiver.js";
import { ServiceProcess } from "../testutil/service-process.js";

let worker: ServiceProcess;
let collector: OtlpReceiver;
let container: StartedPostgreSqlContainer;

beforeAll(async () => {
  container = await startPostgres();
});

afterAll(() => container.stop());

beforeEach(async () => {
  collector = await OtlpReceiver.start();
  worker = await ServiceProcess.start({
    APP_ENV: "test",
    DATABASE_URL: container.getConnectionUri(),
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
