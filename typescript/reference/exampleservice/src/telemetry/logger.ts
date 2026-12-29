import { trace } from "@opentelemetry/api";
import pino, { type DestinationStream, type Logger } from "pino";
import { z } from "zod";
import { ServiceError } from "../core/service-error.js";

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
      // A library can log an error object. Pino would write its text.
      serializers: { err: errorFields },
      hooks: {
        logMethod(args, method) {
          const [first, second] = args as unknown[];
          if (!(first instanceof Error)) {
            method.apply(this, args);
            return;
          }
          const text = typeof second === "string" ? second : "error";
          method.apply(this, [errorFields(first), text]);
        },
      },
    },
    destination,
  );
}

export type ErrorFields = Readonly<{
  error_type: string;
  error_message: string;
  error_stack?: string;
}>;

/** The fields of an error record. The causes are in the stack text. */
export function errorFields(error: unknown): ErrorFields {
  if (!(error instanceof Error)) {
    return {
      error_type: typeof error,
      error_message: "non-error value thrown",
    };
  }
  return {
    error_type: error.name,
    error_message: safeText(error),
    error_stack: stackWithCauses(error),
  };
}

/**
 * The text of a driver, parser or validation error can quote data. Its codes,
 * the constraint and the failed paths cannot.
 */
function safeText(error: Error): string {
  if (error instanceof ServiceError) return error.message;
  const { code, constraint } = error as {
    code?: unknown;
    constraint?: unknown;
  };
  const names = [code, constraint].filter(
    (value): value is string =>
      typeof value === "string" && /^[\w-]{1,64}$/.test(value),
  );
  return [error.name, ...names, ...failedPaths(error)].join(" ");
}

function failedPaths(error: Error): string[] {
  if (!(error instanceof z.ZodError)) return [];
  return error.issues.map(({ path, code }) => `${path.join(".")}:${code}`);
}

/** The first line of a stack repeats the message, so keep only the frames. */
function frames({ message, stack = "" }: Error): string {
  return stack
    .slice(Math.max(0, stack.indexOf(message)) + message.length)
    .split("\n")
    .filter((line) => /^\s+at /.test(line))
    .join("\n");
}

function stackWithCauses(error: Error): string {
  const stacks: string[] = [];
  let current: unknown = error;
  // The limit protects against a cause that refers to itself.
  while (current instanceof Error && stacks.length < 5) {
    stacks.push(`${safeText(current)}\n${frames(current)}`);
    current = current.cause;
  }
  return stacks.join("\ncaused by: ");
}

function activeSpanFields(): Readonly<Record<string, string>> {
  const context = trace.getActiveSpan()?.spanContext();
  if (context === undefined || !trace.isSpanContextValid(context)) return {};
  return { trace_id: context.traceId, span_id: context.spanId };
}
