import { z } from "zod";
import { ServiceError } from "../core/service-error.js";

const PLATFORM_GRACE_MS = 30_000;

const integerString = (minimum: number, maximum: number) =>
  z
    .string()
    .regex(/^\d+$/)
    .transform(Number)
    .pipe(z.int().min(minimum).max(maximum));

const envSchema = z
  .strictObject({
    APP_ENV: z
      .string()
      .regex(/^[a-z][a-z0-9-]{0,31}$/)
      .default("production"),
    APP_VERSION: z.string().min(1).max(100).default("0.0.0-dev"),
    OTEL_SERVICE_NAME: z.string().min(1).max(100).default("widget-projector"),
    HTTP_HOST: z.string().min(1).max(255).default("127.0.0.1"),
    HTTP_PORT: integerString(1, 65_535).prefault("8080"),
    LOG_LEVEL: z.enum(["debug", "info", "warn", "error"]).default("info"),
    CONSUMER_CONCURRENCY: integerString(1, 32).prefault("4"),
    OUTBOX_POLL_INTERVAL_MS: integerString(10, 60_000).prefault("1000"),
    OUTBOX_BATCH_SIZE: integerString(1, 1_000).prefault("100"),
    DRAIN_DELAY_MS: integerString(0, 20_000).prefault("5000"),
    IN_FLIGHT_TIMEOUT_MS: integerString(100, 25_000).prefault("15000"),
    CLOSE_TIMEOUT_MS: integerString(100, 20_000).prefault("5000"),
  })
  .refine(
    (value) =>
      value.DRAIN_DELAY_MS +
        value.IN_FLIGHT_TIMEOUT_MS +
        value.CLOSE_TIMEOUT_MS <
      PLATFORM_GRACE_MS,
    {
      path: ["IN_FLIGHT_TIMEOUT_MS"],
      error: "shutdown phases must total under 30000",
    },
  );

type Environment = z.output<typeof envSchema>;

export type ShutdownBudgets = Readonly<{
  drainDelayMs: number;
  inFlightMs: number;
  closeMs: number;
}>;

export type Config = Readonly<{
  environment: string;
  version: string;
  serviceName: string;
  http: Readonly<{ host: string; port: number }>;
  logLevel: Environment["LOG_LEVEL"];
  consumerConcurrency: number;
  outbox: Readonly<{ pollIntervalMs: number; batchSize: number }>;
  shutdown: ShutdownBudgets;
}>;

export function loadConfig(env: NodeJS.ProcessEnv): Config {
  const names = Object.keys(envSchema.shape);
  const parsed = envSchema.safeParse(
    Object.fromEntries(names.map((name) => [name, env[name]])),
  );
  if (!parsed.success) {
    // Name the keys and the rule. Never print a value: some keys are secrets.
    const issues = parsed.error.issues.map(
      (issue) => `${issue.path.join(".")} ${issue.message}`,
    );
    throw new ServiceError(`invalid configuration: ${issues.join("; ")}`);
  }
  return toConfig(parsed.data);
}

function toConfig(value: Environment): Config {
  return Object.freeze({
    environment: value.APP_ENV,
    version: value.APP_VERSION,
    serviceName: value.OTEL_SERVICE_NAME,
    http: { host: value.HTTP_HOST, port: value.HTTP_PORT },
    logLevel: value.LOG_LEVEL,
    consumerConcurrency: value.CONSUMER_CONCURRENCY,
    outbox: {
      pollIntervalMs: value.OUTBOX_POLL_INTERVAL_MS,
      batchSize: value.OUTBOX_BATCH_SIZE,
    },
    shutdown: {
      drainDelayMs: value.DRAIN_DELAY_MS,
      inFlightMs: value.IN_FLIGHT_TIMEOUT_MS,
      closeMs: value.CLOSE_TIMEOUT_MS,
    },
  });
}
