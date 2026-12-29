import { trace } from "@opentelemetry/api";
import pino, { type DestinationStream, type Logger } from "pino";

export type LogIdentity = Readonly<{
  service: string;
  version: string;
  environment: string;
}>;

type LogLevel = "debug" | "info" | "warn" | "error";

const LEVEL_NAMES: Readonly<Record<string, LogLevel>> = {
  trace: "debug",
  fatal: "error",
};

const SECRET_KEYS = [
  "authorization",
  "cookie",
  "password",
  "token",
  "databaseUrl",
  "connectionString",
];
/** A second defense, for objects up to two levels deep. Do not log secrets. */
const SECRET_PATHS = SECRET_KEYS.flatMap((key) => [
  key,
  `*.${key}`,
  `*.*.${key}`,
]);

export function createLogger(
  identity: LogIdentity,
  level: LogLevel,
  destination: DestinationStream = pino.destination(1),
): Logger {
  return pino(
    {
      level,
      base: identity,
      messageKey: "message",
      timestamp: () => `,"timestamp":"${new Date().toISOString()}"`,
      formatters: {
        level: (label) => ({ level: LEVEL_NAMES[label] ?? label }),
      },
      mixin: activeSpanFields,
      redact: { paths: SECRET_PATHS, censor: "[REDACTED]" },
    },
    destination,
  );
}

export type ErrorFields = Readonly<{
  error_type: string;
  error_message: string;
  error_stack?: string;
}>;

/** The fields of an error record. `cause` stays in the stack text. */
export function errorFields(error: unknown): ErrorFields {
  if (!(error instanceof Error)) {
    return {
      error_type: typeof error,
      error_message: "non-error value thrown",
    };
  }
  return {
    error_type: error.name,
    error_message: error.message,
    error_stack: stackWithCauses(error),
  };
}

function stackWithCauses(error: Error): string {
  const stacks: string[] = [];
  let current: unknown = error;
  // The limit protects against a cause that refers to itself.
  while (current instanceof Error && stacks.length < 5) {
    stacks.push(current.stack ?? current.message);
    current = current.cause;
  }
  return stacks.join("\ncaused by: ");
}

function activeSpanFields(): Readonly<Record<string, string>> {
  const context = trace.getActiveSpan()?.spanContext();
  if (context === undefined || !trace.isSpanContextValid(context)) return {};
  return { trace_id: context.traceId, span_id: context.spanId };
}
