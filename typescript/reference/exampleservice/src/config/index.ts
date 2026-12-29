import { isIP } from "node:net";
import { z } from "zod";
import { ServiceError } from "../core/service-error.js";

const PLATFORM_GRACE_MS = 30_000;

const integerString = (minimum: number, maximum: number) =>
  z
    .string()
    .regex(/^\d+$/)
    .transform(Number)
    .pipe(z.int().min(minimum).max(maximum));

/** Every other environment name follows the rules of production. */
const RELAXED_ENVIRONMENTS: ReadonlySet<string> = new Set([
  "development",
  "test",
]);

const envSchema = z
  .strictObject({
    // An absent environment is production, so a missing setting never opens the service.
    APP_ENV: z
      .string()
      .regex(/^[a-z][a-z0-9-]{0,31}$/)
      .default("production"),
    APP_VERSION: z.string().min(1).max(100).default("0.0.0-dev"),
    OTEL_SERVICE_NAME: z.string().min(1).max(100).default("widgets"),
    HTTP_HOST: z.string().min(1).max(255).default("127.0.0.1"),
    HTTP_PORT: integerString(1, 65_535).prefault("8080"),
    HTTP_CONCURRENCY: integerString(1, 10_000).prefault("100"),
    // Only these peers may name another client address in X-Forwarded-For.
    HTTP_TRUSTED_PROXIES: z
      .string()
      .max(1_000)
      .default("")
      .transform((list) => list.split(",").map((entry) => entry.trim()))
      .transform((entries) => entries.filter((entry) => entry !== ""))
      .refine((entries) => entries.every(isNetwork), {
        error: "must list addresses or networks, without * and without /0",
      }),
    LOG_LEVEL: z.enum(["debug", "info", "warn", "error"]).default("info"),
    DATABASE_URL: z.url({ protocol: /^postgres(ql)?$/ }),
    DATABASE_TIMEOUT_MS: integerString(100, 9_000).prefault("3000"),
    DATABASE_POOL_SIZE: integerString(1, 50).prefault("10"),
    AUTH_ENABLED: z
      .enum(["true", "false"])
      .prefault("true")
      .transform((value) => value === "true"),
    AUTH_ISSUER: z.url({ protocol: /^https?$/ }).optional(),
    AUTH_AUDIENCE: z.string().min(1).max(255).optional(),
    AUTH_JWKS_URL: z.url({ protocol: /^https?$/ }).optional(),
    REQUEST_TIMEOUT_MS: integerString(100, 60_000).prefault("10000"),
    RATE_LIMIT_PER_MINUTE: integerString(1, 1_000_000).prefault("600"),
    DRAIN_DELAY_MS: integerString(0, 20_000).prefault("5000"),
    IN_FLIGHT_TIMEOUT_MS: integerString(100, 25_000).prefault("15000"),
    CLOSE_TIMEOUT_MS: integerString(100, 20_000).prefault("5000"),
  })
  .superRefine((value, context) => {
    const reject = (path: string, message: string): void => {
      context.addIssue({ code: "custom", path: [path], message });
    };
    const relaxed = RELAXED_ENVIRONMENTS.has(value.APP_ENV);
    if (!value.AUTH_ENABLED && !relaxed) {
      reject("AUTH_ENABLED", "cannot be false outside development and test");
    }
    if (value.AUTH_ENABLED && value.AUTH_ISSUER === undefined) {
      reject("AUTH_ISSUER", "is required when authentication is on");
    }
    if (value.AUTH_ENABLED && value.AUTH_AUDIENCE === undefined) {
      reject("AUTH_AUDIENCE", "is required when authentication is on");
    }
    for (const key of ["AUTH_ISSUER", "AUTH_JWKS_URL"] as const) {
      if (!relaxed && value[key]?.startsWith("https://") === false) {
        reject(key, "must use https outside development and test");
      }
    }
    if (!relaxed && !verifiesServer(value.DATABASE_URL)) {
      reject(
        "DATABASE_URL",
        "needs sslmode=verify-full outside development and test",
      );
    }
    const shutdownMs =
      value.DRAIN_DELAY_MS +
      value.IN_FLIGHT_TIMEOUT_MS +
      value.CLOSE_TIMEOUT_MS;
    if (shutdownMs >= PLATFORM_GRACE_MS) {
      reject("IN_FLIGHT_TIMEOUT_MS", "shutdown phases must total under 30000");
    }
  });

/** A prefix of 0 trusts every caller, like `*`. */
function isNetwork(entry: string): boolean {
  const [address = "", prefix, ...rest] = entry.split("/");
  const version = isIP(address);
  if (version === 0 || rest.length > 0) return false;
  if (prefix === undefined) return true;
  const bits = /^\d{1,3}$/.test(prefix) ? Number(prefix) : 0;
  return bits >= 1 && bits <= (version === 4 ? 32 : 128);
}

/** `pg` connects without TLS when the URL does not ask for it. */
function verifiesServer(databaseUrl: string): boolean {
  const { searchParams } = new URL(databaseUrl);
  const modes = searchParams.getAll("sslmode");
  return (
    modes.length === 1 && modes[0] === "verify-full" && !searchParams.has("ssl")
  );
}

type Environment = z.output<typeof envSchema>;

export type AuthConfig =
  | Readonly<{ enabled: false }>
  | Readonly<{
      enabled: true;
      issuer: string;
      audience: string;
      /** Replaces discovery from the issuer. */
      jwksUrl: string | undefined;
    }>;

export type ShutdownBudgets = Readonly<{
  drainDelayMs: number;
  inFlightMs: number;
  closeMs: number;
}>;

export type Config = Readonly<{
  environment: Environment["APP_ENV"];
  version: string;
  serviceName: string;
  http: Readonly<{
    host: string;
    port: number;
    requestTimeoutMs: number;
    concurrency: number;
    trustedProxies: readonly string[];
  }>;
  logLevel: Environment["LOG_LEVEL"];
  database: Readonly<{ url: string; timeoutMs: number; poolSize: number }>;
  auth: AuthConfig;
  rateLimitPerMinute: number;
  shutdown: ShutdownBudgets;
}>;

export class ConfigError extends ServiceError {
  override readonly name = "ConfigError";

  constructor(issues: readonly string[]) {
    super(`invalid configuration: ${issues.join("; ")}`);
  }
}

export function loadConfig(env: NodeJS.ProcessEnv): Config {
  const names = Object.keys(envSchema.shape);
  const parsed = envSchema.safeParse(
    Object.fromEntries(names.map((name) => [name, env[name]])),
  );
  if (!parsed.success) {
    // Name the keys and the rule. Never print a value: some keys are secrets.
    throw new ConfigError(
      parsed.error.issues.map((i) => `${i.path.join(".")} ${i.message}`),
    );
  }
  return toConfig(parsed.data);
}

function toConfig(value: Environment): Config {
  return Object.freeze({
    environment: value.APP_ENV,
    version: value.APP_VERSION,
    serviceName: value.OTEL_SERVICE_NAME,
    http: {
      host: value.HTTP_HOST,
      port: value.HTTP_PORT,
      requestTimeoutMs: value.REQUEST_TIMEOUT_MS,
      concurrency: value.HTTP_CONCURRENCY,
      trustedProxies: value.HTTP_TRUSTED_PROXIES,
    },
    logLevel: value.LOG_LEVEL,
    database: {
      url: value.DATABASE_URL,
      timeoutMs: value.DATABASE_TIMEOUT_MS,
      poolSize: value.DATABASE_POOL_SIZE,
    },
    auth: toAuthConfig(value),
    rateLimitPerMinute: value.RATE_LIMIT_PER_MINUTE,
    shutdown: {
      drainDelayMs: value.DRAIN_DELAY_MS,
      inFlightMs: value.IN_FLIGHT_TIMEOUT_MS,
      closeMs: value.CLOSE_TIMEOUT_MS,
    },
  });
}

function toAuthConfig(value: Environment): AuthConfig {
  const { AUTH_ISSUER: issuer, AUTH_AUDIENCE: audience } = value;
  if (!value.AUTH_ENABLED) return { enabled: false };
  if (issuer === undefined || audience === undefined) {
    throw new ConfigError(["AUTH_ISSUER and AUTH_AUDIENCE are required"]);
  }
  return { enabled: true, issuer, audience, jwksUrl: value.AUTH_JWKS_URL };
}
