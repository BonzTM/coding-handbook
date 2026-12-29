import { describe, expect, it, vi } from "vitest";
import { Instruments } from "../telemetry/instruments.js";
import { createLogger } from "../telemetry/logger.js";
import { FakeClock } from "../testutil/fake-clock.js";
import { LogCapture } from "../testutil/log-capture.js";
import { MemoryBroker } from "./memory-broker.js";
import { MemoryOutbox, OutboxRelay } from "./outbox.js";

const { signal } = new AbortController();

function setUp() {
  const clock = new FakeClock(new Date("2026-08-08T12:00:00Z"));
  const broker = new MemoryBroker(clock);
  const store = new MemoryOutbox();
  const identity = { service: "test", version: "1", environment: "test" };
  const relay = new OutboxRelay({
    pollIntervalMs: 1_000,
    batchSize: 2,
    store,
    broker,
    clock,
    instruments: new Instruments(),
    logger: createLogger(identity, "error", new LogCapture()),
  });
  for (const id of ["one", "two", "three"]) store.add({ id, body: id });
  return { broker, store, clock, relay };
}

describe("OutboxRelay", () => {
  it("publishes in batches and removes what it sent", async () => {
    const { broker, relay, store } = setUp();

    expect(await relay.publishBatch(signal)).toBe(2);
    expect(await relay.publishBatch(signal)).toBe(1);
    expect(await relay.publishBatch(signal)).toBe(0);
    expect([broker.depth, store.size]).toEqual([3, 0]);
  });

  it("keeps a failed message and tries it again after the lease", async () => {
    const { broker, relay, store, clock } = setUp();
    vi.spyOn(broker, "publish").mockRejectedValueOnce(new Error("offline"));

    await expect(relay.publishBatch(signal)).rejects.toThrow("offline");
    expect(store.size).toBe(3);
    expect(await relay.publishBatch(signal)).toBe(1);
    clock.advance(30_000);
    expect(await relay.publishBatch(signal)).toBe(2);
  });

  it("does not claim a message that another relay holds", async () => {
    const { store, clock } = setUp();
    const claim = () =>
      store.claim(2, clock.now(), new Date(clock.now().getTime() + 1_000));

    const first = await claim();
    const second = await claim();
    expect(first.map(({ id }) => id)).toEqual(["one", "two"]);
    expect(second.map(({ id }) => id)).toEqual(["three"]);
  });

  it("stops when the signal aborts", async () => {
    const { relay, store } = setUp();
    const stop = new AbortController();
    const running = relay.run(stop.signal);
    await vi.waitFor(() => {
      expect(store.size).toBe(0);
    });
    stop.abort();

    await expect(running).resolves.toBeUndefined();
  });
});
