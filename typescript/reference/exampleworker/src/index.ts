import type { Logger } from "pino";
import type { Config } from "./config/index.js";
import { SystemClock, type Clock } from "./core/clock.js";
import { WidgetProjector } from "./core/projector.js";
import { buildHealthApp } from "./health/app.js";
import { Readiness } from "./lib/lifecycle/readiness.js";
import { shutDown } from "./lib/lifecycle/shutdown.js";
import { settlesWithin } from "./lib/lifecycle/timing.js";
import { Consumer } from "./messaging/consumer.js";
import { MemoryDeadLetterStore } from "./messaging/dead-letters.js";
import { MemoryInbox } from "./messaging/inbox.js";
import { MemoryBroker } from "./messaging/memory-broker.js";
import { MemoryOutbox, OutboxRelay } from "./messaging/outbox.js";
import { Instruments } from "./telemetry/instruments.js";
import { errorFields } from "./telemetry/logger.js";
import type { Telemetry } from "./telemetry/sdk.js";

const TELEMETRY_FLUSH_MS = 2_000;
/** A part of the inbox key. Never change it. */
const CONSUMER_NAME = "widget-projector";

export type Application = Readonly<{
  start(): Promise<void>;
  /** Skips the drain delay when the process state is unknown. */
  stop(options?: Readonly<{ immediate: boolean }>): Promise<void>;
}>;

export type ApplicationOptions = Readonly<{
  config: Config;
  logger: Logger;
  telemetry: Telemetry;
  /** Receives an error that ends the consumer or the relay. */
  onFatal: (error: unknown) => void;
}>;

export function buildApplication(options: ApplicationOptions): Application {
  const { config, logger, telemetry } = options;
  // Replace the in-memory adapters with a broker client and durable stores.
  const clock = new SystemClock();
  const broker = new MemoryBroker(clock);
  const { consumer, relay } = createTasks(config, broker, clock, logger);
  const intake = new AbortController();
  const attempts = new AbortController();
  const readiness = new Readiness({
    clock,
    check: () => Promise.resolve(broker.isHealthy() && consumer.isAvailable()),
  });
  const health = buildHealthApp(readiness);
  let tasks: Promise<unknown> = Promise.resolve();
  let stopping: Promise<void> | undefined;

  return {
    start: async () => {
      await health.listen({ host: config.http.host, port: config.http.port });
      const signals = { intake: intake.signal, attempts: attempts.signal };
      tasks = Promise.all([consumer.run(signals), relay.run(intake.signal)]);
      tasks.catch(options.onFatal);
      readiness.open();
    },
    stop: ({ immediate } = { immediate: false }) => {
      const steps = {
        beginDrain: () => {
          readiness.drain();
        },
        // Stops intake, then waits for the accepted deliveries.
        closeListener: async () => {
          intake.abort();
          await tasks;
        },
        cancelInFlight: () => {
          attempts.abort(new Error("the worker is stopping"));
        },
        closeResources: async () => {
          await broker.close();
          await health.close();
          await flushTelemetry(telemetry, logger);
        },
      };
      const budgets = immediate
        ? { ...config.shutdown, drainDelayMs: 0 }
        : config.shutdown;
      stopping ??= shutDown(steps, budgets);
      return stopping;
    },
  };
}

function createTasks(
  config: Config,
  broker: MemoryBroker,
  clock: Clock,
  logger: Logger,
) {
  const instruments = new Instruments();
  instruments.observeQueue(() => broker.oldestMessageAgeMs());
  const deadLetters = new MemoryDeadLetterStore();
  const random = Math.random;
  const shared = { broker, clock, instruments, logger, random };
  const consumer = new Consumer({
    ...shared,
    name: CONSUMER_NAME,
    concurrency: config.consumerConcurrency,
    processor: new WidgetProjector(),
    inbox: new MemoryInbox(),
    deadLetters,
  });
  const store = new MemoryOutbox(deadLetters, clock);
  const relay = new OutboxRelay({ ...shared, ...config.outbox, store });
  return { consumer, relay };
}

/** A collector outage costs at most this long and never fails the stop. */
async function flushTelemetry(
  telemetry: Telemetry,
  logger: Logger,
): Promise<void> {
  try {
    if (await settlesWithin(telemetry.shutdown(), TELEMETRY_FLUSH_MS)) return;
    logger.warn("telemetry flush timed out");
  } catch (error: unknown) {
    logger.warn(errorFields(error), "telemetry flush failed");
  }
}
