import { randomUUIDv7 } from "node:crypto";
import type { FastifyInstance } from "fastify";
import type { Logger } from "pino";
import { buildHttpApp } from "./api/app.js";
import type { AuthConfig, Config } from "./config/index.js";
import { SystemClock, type Clock } from "./core/clock.js";
import { shuttingDown } from "./core/errors.js";
import type { WidgetRepository } from "./core/widget-repository.js";
import { parseWidgetId } from "./core/widget-id.js";
import { WidgetService } from "./core/widget-service.js";
import { DatabaseCheck } from "./db/database-check.js";
import { createPool } from "./db/pool.js";
import { PostgresWidgetRepository } from "./db/postgres-widget-repository.js";
import { DevelopmentAuthenticator } from "./lib/auth/development-authenticator.js";
import { ProviderKeys } from "./lib/auth/provider-keys.js";
import {
  TokenAuthenticator,
  type Authenticator,
} from "./lib/auth/token-authenticator.js";
import { Readiness } from "./lib/lifecycle/readiness.js";
import { repeat } from "./lib/lifecycle/repeat.js";
import { shutDown } from "./lib/lifecycle/shutdown.js";
import { settlesWithin } from "./lib/lifecycle/timing.js";
import { LogAuditSink } from "./telemetry/audit.js";
import { Instruments } from "./telemetry/instruments.js";
import { errorFields, type LogIdentity } from "./telemetry/logger.js";
import type { Telemetry } from "./telemetry/sdk.js";

const KEY_REFRESH_MS = 60 * 60 * 1_000;
const PURGE_INTERVAL_MS = 10 * 60 * 1_000;
const RETRY_MS = 5_000;
const PURGE_BATCH = 1_000;
const TELEMETRY_FLUSH_MS = 2_000;

export type Application = Readonly<{
  start(): Promise<void>;
  /** Skips the drain delay when the process state is unknown. */
  stop(options?: Readonly<{ immediate: boolean }>): Promise<void>;
}>;

export type ApplicationOptions = Readonly<{
  config: Config;
  identity: LogIdentity;
  logger: Logger;
  telemetry: Telemetry;
}>;

type Background = Readonly<{
  logger: Logger;
  signal: AbortSignal;
  tasks: Promise<void>[];
}>;

export async function buildApplication(
  options: ApplicationOptions,
): Promise<Application> {
  const { config, logger, telemetry } = options;
  const clock = new SystemClock();
  const lifetime = new AbortController();
  const requests = new AbortController();
  const tasks: Promise<void>[] = [];
  const background = { logger, signal: lifetime.signal, tasks };
  const connection = {
    ...config.database,
    applicationName: config.serviceName,
    onIdleError: (error: Error) => {
      logger.warn(errorFields(error), "idle database connection closed");
    },
  };
  const pool = createPool(connection);
  const databaseCheck = new DatabaseCheck(connection);
  const repository = new PostgresWidgetRepository(pool);
  const authenticator = createAuthenticator(config.auth, clock, background);
  const readiness = new Readiness({
    clock,
    check: async () => {
      await databaseCheck.run();
      return authenticator.isReady();
    },
  });
  const app = await buildHttpApp({
    logger,
    readiness,
    authenticator,
    widgets: new WidgetService({
      repository,
      clock,
      createId: () => parseWidgetId(randomUUIDv7()),
    }),
    audit: new LogAuditSink(options.identity),
    instruments: new Instruments(),
    cancelSignal: requests.signal,
    requestTimeoutMs: config.http.requestTimeoutMs,
    concurrency: config.http.concurrency,
    trustedProxies: config.http.trustedProxies,
    rateLimitPerMinute: config.rateLimitPerMinute,
    telemetryPlugin: telemetry.fastifyPlugin,
  });
  return createLifecycle(config, app, readiness, {
    onStart: () => {
      tasks.push(purgeExpiredRecords(repository, clock, background));
    },
    cancelInFlight: () => {
      requests.abort(shuttingDown());
    },
    closeResources: async () => {
      lifetime.abort();
      await Promise.all(tasks);
      await Promise.all([pool.end(), databaseCheck.close()]);
      await flushTelemetry(telemetry, logger);
    },
  });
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

type LifecycleSteps = Readonly<{
  onStart: () => void;
  cancelInFlight: () => void;
  closeResources: () => Promise<void>;
}>;

function createLifecycle(
  config: Config,
  app: FastifyInstance,
  readiness: Readiness,
  steps: LifecycleSteps,
): Application {
  let stopping: Promise<void> | undefined;
  return {
    start: async () => {
      steps.onStart();
      await app.listen({ host: config.http.host, port: config.http.port });
      readiness.open();
    },
    stop: ({ immediate } = { immediate: false }) => {
      const budgets = immediate
        ? { ...config.shutdown, drainDelayMs: 0 }
        : config.shutdown;
      stopping ??= shutDown(
        {
          beginDrain: () => {
            readiness.drain();
          },
          closeListener: () => app.close(),
          cancelInFlight: steps.cancelInFlight,
          closeResources: steps.closeResources,
        },
        budgets,
      );
      return stopping;
    },
  };
}

function createAuthenticator(
  auth: AuthConfig,
  clock: Clock,
  background: Background,
): Authenticator {
  if (!auth.enabled) {
    background.logger.warn("authentication is off");
    return new DevelopmentAuthenticator();
  }
  const { issuer, audience, jwksUrl } = auth;
  const { signal } = background;
  const keys = new ProviderKeys({ issuer, jwksUrl, clock, signal });
  background.tasks.push(
    repeat(() => keys.refresh(), {
      intervalMs: KEY_REFRESH_MS,
      retryMs: RETRY_MS,
      signal,
      onError: (error) => {
        background.logger.warn(errorFields(error), "key refresh failed");
      },
    }),
  );
  return new TokenAuthenticator({ issuer, audience, keys, clock });
}

function purgeExpiredRecords(
  repository: WidgetRepository,
  clock: Clock,
  background: Background,
): Promise<void> {
  return repeat(
    async (signal) => {
      let deleted = PURGE_BATCH;
      while (deleted === PURGE_BATCH && !signal.aborted) {
        deleted = await repository.purgeExpiredRecords(
          clock.now(),
          PURGE_BATCH,
        );
      }
    },
    {
      intervalMs: PURGE_INTERVAL_MS,
      retryMs: PURGE_INTERVAL_MS,
      signal: background.signal,
      onError: (error) => {
        background.logger.warn(errorFields(error), "purge failed");
      },
    },
  );
}
