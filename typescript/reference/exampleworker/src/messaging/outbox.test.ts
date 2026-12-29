import { describe, expect, it, vi } from "vitest";
import { Instruments } from "../telemetry/instruments.js";
import { createLogger } from "../telemetry/logger.js";
import { FakeClock } from "../testutil/fake-clock.js";
import { LogCapture } from "../testutil/log-capture.js";
import type { OutgoingMessage } from "./broker.js";
import { MemoryDeadLetterStore } from "./dead-letters.js";
import { MemoryBroker } from "./memory-broker.js";
import { MemoryOutbox, OutboxRelay } from "./outbox.js";

const { signal } = new AbortController();

function setUp() {
  const clock = new FakeClock(new Date("2026-08-08T12:00:00Z"));
  const broker = new MemoryBroker(clock);
  const deadLetters = new MemoryDeadLetterStore();
  const store = new MemoryOutbox(deadLetters, clock);
  const logs = new LogCapture();
  const identity = { service: "test", version: "1", environment: "test" };
  const createRelay = () =>
    new OutboxRelay({
      pollIntervalMs: 1_000,
      batchSize: 2,
      store,
      broker,
      clock,
      random: () => 0.5,
      instruments: new Instruments(),
      logger: createLogger(identity, "warn", logs),
    });
  for (const id of ["one", "two", "three"]) {
    store.add({
      messageId: id,
      id,
      type: "test",
      subject: "widget-1",
      body: id,
    });
  }
  const publish = vi.spyOn(broker, "publish");
  const published = () => publish.mock.calls.map(([{ id }]) => id);
  return {
    broker,
    clock,
    createRelay,
    deadLetters,
    logs,
    publish,
    published,
    relay: createRelay(),
    store,
  };
}

/** Refuses one message for ever. The broker answers everything else. */
const refuse =
  (refused: string) =>
  ({ id }: OutgoingMessage): Promise<void> =>
    id === refused
      ? Promise.reject(new Error("message too large"))
      : Promise.resolve();

describe("OutboxRelay", () => {
  it("publishes in order and continues at once after a full batch", async () => {
    const { published, relay, store } = setUp();

    expect(await relay.publishBatch(signal)).toBe(0);
    expect(await relay.publishBatch(signal)).toBe(1_000);
    expect(published()).toEqual(["one", "two", "three"]);
    expect(store.size).toBe(0);
  });

  it("dead-letters a refused message and publishes the later ones", async () => {
    const { deadLetters, logs, publish, published, relay, store } = setUp();
    publish.mockImplementation(refuse("one"));
    const waits: number[] = [];
    for (let batch = 0; batch < 4; batch += 1) {
      waits.push(await relay.publishBatch(signal));
    }

    expect(waits).toEqual([500, 2_000, 8_000, 30_000]);
    expect(published()).toEqual(["one", "one", "one", "one"]);
    await relay.publishBatch(signal);
    await relay.publishBatch(signal);
    expect(published().slice(4)).toEqual(["one", "two", "three"]);
    expect(deadLetters.letters).toMatchObject([
      { messageId: "one", class: "exhausted", attempts: 5 },
    ]);
    expect(logs.records()).toHaveLength(5);
    for (const record of logs.records()) {
      expect(record).toMatchObject({
        event_id: "one",
        event_type: "test",
        event_subject: "widget-1",
      });
    }
    expect(store.size).toBe(0);
  });

  it("counts nothing while the broker is unavailable", async () => {
    const { broker, deadLetters, publish, relay, store } = setUp();
    publish.mockRejectedValue(new Error("connection refused"));
    const check = vi
      .spyOn(broker, "check")
      .mockRejectedValue(new Error("connection refused"));
    for (let batch = 0; batch < 20; batch += 1) {
      expect(await relay.publishBatch(signal)).toBe(1_000);
    }
    check.mockRestore();
    publish.mockRestore();
    await relay.publishBatch(signal);
    await relay.publishBatch(signal);

    expect(store.size).toBe(0);
    expect(deadLetters.letters).toEqual([]);
  });

  it("lets one relay work at a time", async () => {
    const { createRelay, publish, published, relay } = setUp();
    const gate = Promise.withResolvers<undefined>();
    publish.mockImplementationOnce(() => gate.promise);
    const first = relay.publishBatch(signal);

    expect(await createRelay().publishBatch(signal)).toBe(1_000);
    expect(published()).toEqual(["one"]);
    gate.resolve(undefined);
    await first;
    expect(published()).toEqual(["one", "two"]);
  });

  it("ends a batch at its time limit", async () => {
    const { clock, publish, published, relay } = setUp();
    publish.mockImplementation(() => {
      clock.advance(10_000);
      return Promise.resolve();
    });

    expect(await relay.publishBatch(signal)).toBe(0);
    expect(published()).toEqual(["one"]);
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

  it("cannot publish the same message ID twice", async () => {
    const { broker } = setUp();
    const message = {
      messageId: "1",
      id: "1",
      type: "t",
      subject: "s",
      body: "",
    };
    await broker.publish(message, signal);
    await broker.publish(message, signal);
    expect(broker.depth).toBe(1);
    await broker.publish({ ...message, messageId: "2" }, signal);

    expect(broker.depth).toBe(2);
  });
});
