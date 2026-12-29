// Publishes dead letters again and exits: node dist/redrive.js [limit]
import { randomUUIDv7 } from "node:crypto";
import { z } from "zod";
import { loadConfig } from "./config/index.js";
import { ServiceError } from "./core/service-error.js";
import { createPool } from "./db/pool.js";
import { redrive } from "./db/redrive.js";
import { CONSUMER_NAME } from "./messaging/consumer-name.js";
import { createLogger, errorFields } from "./telemetry/logger.js";

const DEFAULT_LIMIT = 100;
const TIMEOUT_MS = 3_000;
const limitSchema = z
  .string()
  .regex(/^[1-9]\d{0,5}$/)
  .transform(Number);

async function run(argument: string | undefined): Promise<void> {
  const config = loadConfig(process.env);
  const limit = limitSchema.safeParse(argument ?? String(DEFAULT_LIMIT));
  if (!limit.success) throw new ServiceError("the limit is not a number");
  if (config.databaseUrl === undefined) {
    throw new ServiceError("DATABASE_URL is not set");
  }
  const { environment, serviceName: service, version } = config;
  const logger = createLogger({ service, version, environment }, "info");
  const stop = new AbortController();
  for (const signal of ["SIGTERM", "SIGINT"] as const) {
    process.once(signal, () => {
      stop.abort(new ServiceError("stopped before the end"));
    });
  }
  const pool = createPool({
    url: config.databaseUrl,
    applicationName: `${service}-redrive`,
    poolSize: 1,
    timeoutMs: TIMEOUT_MS,
    onIdleError: (error) => {
      logger.warn(errorFields(error), "idle database connection closed");
    },
  });
  try {
    const result = await redrive({
      pool,
      consumer: CONSUMER_NAME,
      limit: limit.data,
      createMessageId: randomUUIDv7,
      logger,
      signal: stop.signal,
    });
    logger.info(result, "redrive finished");
  } finally {
    await pool.end();
  }
}

run(process.argv[2]).catch((error: unknown) => {
  process.stderr.write(`redrive failed: ${errorFields(error).error_message}\n`);
  process.exitCode = 1;
});
