import type { Logger } from "pino";
import type { Config } from "./config/index.js";
import { SystemClock, type Clock } from "./core/clock.js";
import { WidgetProjector } from "./core/projector.js";
import { DatabaseCheck } from "./db/database-check.js";
import { createPool } from "./db/pool.js";
import { PostgresDeadLetterStore } from "./db/postgres-dead-letters.js";
import { PostgresInbox } from "./db/postgres-inbox.js";
import { PostgresOutbox } from "./db/postgres-outbox.js";
import { buildHealthApp } from "./health/app.js";
import { Readiness } from "./lib/lifecycle/readiness.js";
import { shutDown } from "./lib/lifecycle/shutdown.js";
import { settlesWithin } from "./lib/lifecycle/timing.js";
import { CONSUMER_NAME } from "./messaging/consumer-name.js";
import { Consumer } from "./messaging/consumer.js";
import {
  MemoryDeadLetterStore,
  type DeadLetterStore,
} from "./messaging/dead-letters.js";
import { MemoryInbox, type Inbox } from "./messaging/inbox.js";
import { MemoryBroker } from "./messaging/memory-broker.js";
import {
  MemoryOutbox,
  OutboxRelay,
  type OutboxStore,
} from "./messaging/outbox.js";
import { Instruments } from "./telemetry/instruments.js";
import { errorFields } from "./telemetry/logger.js";
import type { Telemetry } from "./telemetry/sdk.js";

const TELEMETRY_FLUSH_MS = 2_000;
const DATABASE_TIMEOUT_MS = 3_000;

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
  // Replace the in-memory broker with the client of your broker.
  const clock = new SystemClock();
  const broker = new MemoryBroker(clock);
  const stores = createStores(config, clock, logger);
  const { consumer, relay } = createTasks(
    config,
    broker,
    stores,
    logger,
    clock,
  );
  const intake = new AbortController();
  const attempts = new AbortController();
  const readiness = new Readiness({
    clock,
    check: async () => {
      // Ask the database itself. Without messages, the consumer would not notice.
      await stores.inbox.check();
      return broker.isHealthy() && consumer.isAvailable();
    },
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
          await stores.close();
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

type Stores = Readonly<{
  inbox: Inbox;
  outbox: OutboxStore;
  deadLetters: DeadLetterStore;
  close: () => Promise<void>;
}>;

function createStores(config: Config, clock: Clock, logger: Logger): Stores {
  if (config.databaseUrl === undefined) {
    logger.warn("the stores are in memory");
    const deadLetters = new MemoryDeadLetterStore();
    return {
      inbox: new MemoryInbox(),
      outbox: new MemoryOutbox(deadLetters, clock),
      deadLetters,
      close: () => Promise.resolve(),
    };
  }
  const connection = {
    url: config.databaseUrl,
    applicationName: config.serviceName,
    onIdleError: (error: Error) => {
      logger.warn(errorFields(error), "idle database connection closed");
    },
  };
  const pool = createPool({
    ...connection,
    // One client for each attempt, its attempt count and the relay.
    poolSize: config.consumerConcurrency + 2,
    timeoutMs: DATABASE_TIMEOUT_MS,
  });
  const check = new DatabaseCheck(connection);
  return {
    inbox: new PostgresInbox(pool, clock, () => check.run()),
    outbox: new PostgresOutbox(pool, clock),
    deadLetters: new PostgresDeadLetterStore(pool),
    close: async () => {
      await Promise.all([pool.end(), check.close()]);
    },
  };
}

function createTasks(
  config: Config,
  broker: MemoryBroker,
  stores: Stores,
  logger: Logger,
  clock: Clock,
) {
  const instruments = new Instruments();
  instruments.observeQueue(() => broker.oldestMessageAgeMs());
  const random = Math.random;
  const shared = { broker, clock, instruments, logger, random };
  const consumer = new Consumer({
    ...shared,
    name: CONSUMER_NAME,
    concurrency: config.consumerConcurrency,
    processor: new WidgetProjector(),
    inbox: stores.inbox,
    deadLetters: stores.deadLetters,
  });
  const relay = new OutboxRelay({
    ...shared,
    ...config.outbox,
    store: stores.outbox,
  });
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
