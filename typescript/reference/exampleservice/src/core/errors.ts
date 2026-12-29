import { ServiceError } from "./service-error.js";

export type ErrorCode =
  | "invalid_cursor"
  | "idempotency_key_invalid"
  | "unauthenticated"
  | "forbidden"
  | "not_found"
  | "method_not_allowed"
  | "widget_name_taken"
  | "version_conflict"
  | "idempotency_in_progress"
  | "idempotency_key_reused"
  | "rate_limited"
  | "dependency_unavailable"
  | "overloaded"
  | "shutting_down"
  | "deadline_exceeded";

export type AppErrorOptions = ErrorOptions &
  Readonly<{
    /** The connection broke before the result of a write was known. */
    outcomeUnknown?: boolean;
  }>;

export class AppError extends ServiceError {
  override readonly name = "AppError";
  readonly code: ErrorCode;
  readonly outcomeUnknown: boolean;

  constructor(code: ErrorCode, message: string, options?: AppErrorOptions) {
    super(message, options);
    this.code = code;
    this.outcomeUnknown = options?.outcomeUnknown ?? false;
  }
}

export const unauthenticated = (cause?: unknown): AppError =>
  new AppError("unauthenticated", "A valid access token is required.", {
    cause,
  });

export const forbidden = (): AppError =>
  new AppError("forbidden", "The caller does not have the required role.");

export const invalidCursor = (cause?: unknown): AppError =>
  new AppError("invalid_cursor", "The cursor is not valid.", { cause });

export const notFound = (): AppError =>
  new AppError("not_found", "The resource does not exist.");

export const widgetNameTaken = (): AppError =>
  new AppError("widget_name_taken", "A widget with that name exists.");

export const versionConflict = (): AppError =>
  new AppError("version_conflict", "The resource changed after you read it.");

export const idempotencyKeyReused = (): AppError =>
  new AppError(
    "idempotency_key_reused",
    "The idempotency key belongs to a different request.",
  );

export const idempotencyInProgress = (): AppError =>
  new AppError(
    "idempotency_in_progress",
    "A request with this idempotency key is still running.",
  );

export const dependencyUnavailable = (
  cause: unknown,
  outcomeUnknown = false,
): AppError =>
  new AppError(
    "dependency_unavailable",
    "A required dependency is unavailable.",
    { cause, outcomeUnknown },
  );

export const overloaded = (): AppError =>
  new AppError("overloaded", "Too many requests are in progress. Try again.");

export const deadlineExceeded = (): AppError =>
  new AppError("deadline_exceeded", "The request did not finish in time.");

export const shuttingDown = (): AppError =>
  new AppError("shutting_down", "The service is stopping. Try again.");
