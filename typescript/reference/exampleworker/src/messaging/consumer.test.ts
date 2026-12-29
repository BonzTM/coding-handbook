import { randomUUID } from "node:crypto";
import {
  AggregationTemporality,
  InMemoryMetricExporter,
  MeterProvider,
  PeriodicExportingMetricReader,
} from "@opentelemetry/sdk-metrics";
import {
  context,
  metrics,
  propagation,
  trace,
  type TextMapPropagator,
} from "@opentelemetry/api";
import {
  InMemorySpanExporter,
  SimpleSpanProcessor,
  TracerProvider,
} from "@opentelemetry/sdk-trace";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PermanentError, type EventProcessor } from "../core/events.js";
import { Instruments } from "../telemetry/instruments.js";
import { createLogger } from "../telemetry/logger.js";
import { buildEvent, WIDGET_ID } from "../testutil/events.js";
import { FakeClock } from "../testutil/fake-clock.js";
import { LogCapture } from "../testutil/log-capture.js";
import { Consumer } from "./consumer.js";
import { MemoryDeadLetterStore } from "./dead-letters.js";
import type { Delivery } from "./broker.js";
import { MemoryInbox, type Attempt, type EventKey } from "./inbox.js";
import { MemoryBroker } from "./memory-broker.js";

const identity = { service: "test", version: "1", environment: "test" };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

type Process = EventProcessor["process"];

/** The consumer's database. It fails every call while it is down. */
class SwitchableInbox extends MemoryInbox {
  available = true;

  override async beginAttempt(event: EventKey): Promise<Attempt> {
    await this.check();
    return super.beginAttempt(event);
  }

  override async takeBackAttempt(event: EventKey): Promise<void> {
    await this.check();
    return super.takeBackAttempt(event);
  }

  override check(): Promise<void> {
    return this.available
      ? Promise.resolve()
      : Promise.reject(new Error("connection refused"));
  }
}

/** Loses the first acknowledgements, then delivers the message again. */
class LossyBroker extends MemoryBroker {
  acksToLose = 0;

  override async *subscribe(signal: AbortSignal): AsyncIterable<Delivery> {
    for await (const delivery of super.subscribe(signal)) {
      yield {
        ...delivery,
        ack: async () => {
          if (this.acksToLose === 0) return delivery.ack();
          this.acksToLose -= 1;
          await delivery.release();
          throw new Error("connection reset");
        },
      };
    }
  }
}

const CONSUMER = "widget-projector";

function setUp(
  process: Process,
  { concurrency = 4, name = CONSUMER, inbox = new SwitchableInbox() } = {},
) {
  const clock = new FakeClock(new Date("2026-08-08T12:00:00Z"));
  const broker = new LossyBroker(clock);
  const deadLetters = new MemoryDeadLetterStore();
  const logs = new LogCapture();
  const intake = new AbortController();
  const attempts = new AbortController();
  const spy = vi.fn(process);
  const consumer = new Consumer({
    name,
    concurrency,
    broker,
    inbox,
    deadLetters,
    clock,
    processor: { process: spy },
    random: () => 0.5,
    instruments: new Instruments(),
    logger: createLogger(identity, "debug", logs),
  });
  const signals = { intake: intake.signal, attempts: attempts.signal };
  const running = consumer.run(signals);
  const publish = (event: object) =>
    broker.publish(
      {
        messageId: randomUUID(),
        id: "event-1",
        type: "test",
        subject: "test",
        body: JSON.stringify(event),
      },
      intake.signal,
    );
  const stop = async () => {
    intake.abort();
    await running;
  };
  return {
    attempts,
    broker,
    clock,
    consumer,
    deadLetters,
    inbox,
    logs,
    publish,
    spy,
    stop,
  };
}

const advance = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const succeed: Process = () => Promise.resolve();
const failWith =
  (error: Error): Process =>
  () =>
    Promise.reject(error);
const hang: Process = () => new Promise(() => undefined);

describe("one message", () => {
  it("is applied once for two deliveries", async () => {
    const { broker, publish, spy, stop } = setUp(succeed);
    const event = buildEvent();
    await publish(event);
    await publish(event);
    await advance(0);

    expect(spy).toHaveBeenCalledTimes(1);
    expect(broker.depth).toBe(0);
    await stop();
  });

  it("is applied by each consumer that shares the database", async () => {
    const inbox = new SwitchableInbox();
    const first = setUp(succeed, { inbox });
    const second = setUp(succeed, { inbox, name: "widget-search" });
    const event = buildEvent();
    await first.publish(event);
    await second.publish(event);
    await advance(0);

    expect(first.spy).toHaveBeenCalledTimes(1);
    expect(second.spy).toHaveBeenCalledTimes(1);
    await Promise.all([first.stop(), second.stop()]);
  });

  it("stays applied when its acknowledgement is lost many times", async () => {
    const { broker, publish, spy, deadLetters, stop } = setUp(succeed);
    broker.acksToLose = 8;
    await publish(buildEvent());
    await advance(120_000);

    expect(spy).toHaveBeenCalledTimes(1);
    expect(deadLetters.letters).toEqual([]);
    expect(broker.depth).toBe(0);
    await stop();
  });

  it("is applied by the second attempt", async () => {
    const { publish, spy, broker, deadLetters, stop } = setUp(
      vi
        .fn<Process>()
        .mockRejectedValueOnce(new Error("deadlock"))
        .mockResolvedValue(undefined),
    );
    await publish(buildEvent());
    await advance(499);
    expect(spy).toHaveBeenCalledTimes(1);
    await advance(1);

    expect(spy).toHaveBeenCalledTimes(2);
    expect(broker.depth).toBe(0);
    expect(deadLetters.letters).toEqual([]);
    await stop();
  });

  it("is exhausted when it always fails, and later events continue", async () => {
    const poison = "0197a1b2-0000-7000-8000-00000000dead";
    const { publish, spy, deadLetters, broker, stop } = setUp((event) =>
      event.widgetId === poison
        ? Promise.reject(
            Object.assign(new Error(`refused "Meter"`), { code: "22021" }),
          )
        : Promise.resolve(),
    );
    const data = { widgetId: poison, name: "Meter", version: 1 };
    await publish(buildEvent({ subject: poison, data }));
    await publish(buildEvent());
    await advance(0);
    expect(broker.depth).toBe(1);
    await advance(120_000);

    expect(spy).toHaveBeenCalledTimes(6);
    expect(deadLetters.letters).toMatchObject([
      { class: "exhausted", attempts: 5, reason: "Error 22021" },
    ]);
    await stop();
  });

  it("counts an attempt that hangs", async () => {
    const { publish, deadLetters, broker, stop } = setUp(hang);
    await publish(buildEvent());
    await advance(5 * 10_000 + 60_000);

    expect(deadLetters.letters).toMatchObject([
      { class: "exhausted", attempts: 5 },
    ]);
    expect(broker.depth).toBe(0);
    await stop();
  });

  it("is exhausted when the process crashed in every attempt", async () => {
    const { publish, spy, inbox, deadLetters, stop } = setUp(succeed);
    const event = buildEvent();
    for (let crash = 0; crash < 5; crash += 1) {
      await inbox.beginAttempt({ consumer: CONSUMER, ...event });
    }
    await publish(event);
    await advance(0);

    expect(spy).not.toHaveBeenCalled();
    expect(deadLetters.letters).toMatchObject([{ class: "exhausted" }]);
    await stop();
  });

  it("is dead-lettered at once when a domain rule rejects it", async () => {
    const { publish, spy, deadLetters, stop } = setUp(
      failWith(new PermanentError("not allowed")),
    );
    await publish(buildEvent());
    await advance(0);

    expect(spy).toHaveBeenCalledTimes(1);
    expect(deadLetters.letters).toMatchObject([{ class: "permanent" }]);
    await stop();
  });

  it("is dead-lettered at once when nobody can parse it", async () => {
    const { publish, spy, deadLetters, stop } = setUp(succeed);
    await publish({ hello: "world" });
    await advance(0);

    expect(spy).not.toHaveBeenCalled();
    expect(deadLetters.letters).toMatchObject([{ class: "invalid" }]);
    await stop();
  });

  it("is invalid when nobody knows its type", async () => {
    const { publish, spy, deadLetters, stop } = setUp(succeed);
    await publish(buildEvent({ type: "widgets.widget.moved.v1" }));
    await advance(0);

    expect(spy).not.toHaveBeenCalled();
    expect(deadLetters.letters).toMatchObject([
      { class: "invalid", consumer: CONSUMER },
    ]);
    await stop();
  });

  it("comes back when the dead-letter write fails", async () => {
    const { publish, deadLetters, broker, stop } = setUp(succeed);
    vi.spyOn(deadLetters, "add").mockRejectedValueOnce(new Error("full"));
    await publish({ hello: "world" });
    await advance(0);
    expect(broker.depth).toBe(1);
    await advance(1_000);

    expect(deadLetters.letters).toHaveLength(1);
    expect(broker.depth).toBe(0);
    await stop();
  });
});

it.each([
  ["a retry and a dead letter", {}, () => failWith(new Error("deadlock"))],
  ["an unknown type", { type: "widgets.widget.moved.v1" }, () => succeed],
  ["a wrong payload", { data: {} }, () => succeed],
])(
  "names the event in every record about %s",
  async (_name, change, process) => {
    const { logs, publish, stop } = setUp(process());
    const event = buildEvent(change);
    await publish(event);
    await advance(120_000);
    await stop();
    const records = logs.records();

    expect(records.length).toBeGreaterThan(0);
    for (const record of records) {
      expect(record).toMatchObject({
        event_id: event.id,
        event_type: event.type,
        event_subject: event.subject,
      });
    }
  },
);

describe("an outage", () => {
  it("dead-letters nothing and applies every event afterwards", async () => {
    const context = setUp(succeed);
    const { publish, spy, inbox, consumer, deadLetters, broker } = context;
    inbox.available = false;
    for (let index = 0; index < 3; index += 1) await publish(buildEvent());
    await advance(10 * 60_000);

    expect(consumer.isAvailable()).toBe(false);
    expect(spy).not.toHaveBeenCalled();
    expect(broker.depth).toBe(3);
    inbox.available = true;
    await advance(60_000);

    expect(consumer.isAvailable()).toBe(true);
    expect(spy).toHaveBeenCalledTimes(3);
    expect(broker.depth).toBe(0);
    expect(deadLetters.letters).toEqual([]);
    await context.stop();
  });

  it("does not count the attempt that it interrupts", async () => {
    let interrupted = false;
    const context = setUp(() => {
      if (interrupted) return Promise.reject(new Error("still broken"));
      interrupted = true;
      context.inbox.available = false;
      return Promise.reject(new Error("connection reset"));
    });
    await context.publish(buildEvent());
    await advance(5_000);
    context.inbox.available = true;
    await advance(5 * 60_000);

    expect(context.spy).toHaveBeenCalledTimes(1 + 5);
    expect(context.deadLetters.letters).toMatchObject([{ attempts: 5 }]);
    await context.stop();
  });

  it("ends when the worker stops", async () => {
    const { publish, inbox, broker, stop } = setUp(succeed);
    inbox.available = false;
    await publish(buildEvent());
    await advance(5_000);
    await stop();

    expect(broker.depth).toBe(1);
  });
});

describe("parallel work", () => {
  it("never exceeds the configured concurrency", async () => {
    let active = 0;
    let highest = 0;
    const gate = Promise.withResolvers<undefined>();
    const { publish, stop } = setUp(
      async () => {
        active += 1;
        highest = Math.max(highest, active);
        await gate.promise;
        active -= 1;
      },
      { concurrency: 2 },
    );
    for (let index = 0; index < 6; index += 1) {
      await publish(buildEvent({ subject: `widget-${String(index)}` }));
    }
    await advance(0);
    expect(highest).toBe(2);
    gate.resolve(undefined);
    await advance(0);

    expect(highest).toBe(2);
    await stop();
  });

  it("handles one event of a subject at a time, in order", async () => {
    const order: string[] = [];
    const { publish, stop } = setUp(async ({ version }) => {
      order.push(`start ${String(version)}`);
      await new Promise((resolve) => setTimeout(resolve, 10));
      order.push(`end ${String(version)}`);
    });
    for (const version of [1, 2]) {
      const data = { widgetId: WIDGET_ID, name: "Meter", version };
      await publish(buildEvent({ data }));
    }
    await advance(20);

    expect(order).toEqual(["start 1", "end 1", "start 2", "end 2"]);
    await stop();
  });

  it("waits for accepted work, then returns it without an attempt", async () => {
    const { publish, broker, inbox, attempts, deadLetters, stop } = setUp(hang);
    const event = buildEvent();
    await publish(event);
    await advance(0);
    const stopped = stop();
    await advance(1_000);
    expect(broker.depth).toBe(1);
    attempts.abort(new Error("stopping"));
    await stopped;

    expect(broker.depth).toBe(1);
    expect(await inbox.beginAttempt({ consumer: CONSUMER, ...event })).toBe(1);
    expect(deadLetters.letters).toEqual([]);
  });
});

it("reports the age of the oldest message", async () => {
  const { publish, clock, broker, attempts, stop } = setUp(hang);
  expect(broker.oldestMessageAgeMs()).toBe(0);
  await publish(buildEvent());
  clock.advance(90_000);
  await advance(0);

  expect(broker.oldestMessageAgeMs()).toBe(90_000);
  const stopped = stop();
  attempts.abort(new Error("stopping"));
  await stopped;
});

describe("telemetry", () => {
  /** Reads traceparent only. The SDK registers the full W3C propagator. */
  const propagator: TextMapPropagator<Record<string, string>> = {
    fields: () => ["traceparent"],
    inject: () => undefined,
    extract: (active, carrier) => {
      const [, traceId, spanId] = carrier.traceparent?.split("-") ?? [];
      if (traceId === undefined || spanId === undefined) return active;
      const remote = { traceId, spanId, traceFlags: 1, isRemote: true };
      return trace.setSpanContext(active, remote);
    },
  };

  afterEach(() => {
    trace.disable();
    metrics.disable();
    propagation.disable();
    context.disable();
  });

  it("continues the publisher trace and counts the outcome", async () => {
    const spans = new InMemorySpanExporter();
    const points = new InMemoryMetricExporter(
      AggregationTemporality.CUMULATIVE,
    );
    const meters = new MeterProvider({
      readers: [new PeriodicExportingMetricReader({ exporter: points })],
    });
    trace.setGlobalTracerProvider(
      new TracerProvider({
        spanProcessors: [new SimpleSpanProcessor({ exporter: spans })],
      }),
    );
    metrics.setGlobalMeterProvider(meters);
    propagation.setGlobalPropagator(propagator);

    const { broker, publish, stop } = setUp(succeed);
    broker.acksToLose = 1;
    await publish(buildEvent());
    await vi.advanceTimersByTimeAsync(0);
    await stop();
    // The exporter resolves through a real timer.
    vi.useRealTimers();
    await meters.forceFlush();

    expect(spans.getFinishedSpans()).toMatchObject([
      {
        name: "process widgets.widget.created.v1",
        parentSpanContext: { spanId: "00f067aa0ba902b7" },
        attributes: { outcome: "ack_failed" },
      },
      { attributes: { outcome: "duplicate" } },
    ]);
    const exported = JSON.stringify(points.getMetrics());
    expect(exported).toContain("messaging.process.duration");
    expect(exported).toContain("widgets.events.processed");
    expect(exported).toContain('"outcome":"ack_failed"');
    expect(exported).toContain('"outcome":"duplicate"');
    expect(exported).not.toContain("tenant-1");
  });
});
