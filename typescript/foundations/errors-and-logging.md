# Errors And Logging

Failure and structured-logging rules that preserve causes without leaking sensitive data.

## Default Approach

Model expected outcomes explicitly, throw typed errors for exceptional failures, and log once where action is possible.

### Error Taxonomy

Define a small repository-owned taxonomy such as validation, not-found, conflict, authorization, dependency, timeout, cancellation, and internal errors. Each type carries stable machine-readable identity, a safe message, and an optional `cause`.

Use discriminated result unions for routine business alternatives a caller must handle. Use exceptions for infrastructure and invariant failures. Never require callers to parse message text.

Catch values are `unknown`. Narrow with `instanceof Error` or a dedicated normalizer. Preserve `cause` when wrapping and keep the original stack available to internal telemetry.

Use a typed base with a stable code and native cause chaining:

```ts
export type ErrorCode =
  | "widget_not_found"
  | "widget_conflict"
  | "dependency_failed";

export class AppError extends Error {
  readonly code: ErrorCode;

  constructor(code: ErrorCode, message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "AppError";
    this.code = code;
  }
}

export class DependencyError extends AppError {
  constructor(message: string, cause: unknown) {
    super("dependency_failed", message, { cause });
    this.name = "DependencyError";
  }
}
```

Codes are closed, machine-readable vocabulary. Messages remain safe summaries and never carry secrets or raw dependency responses.

### Boundary Mapping

The [HTTP contract](../../platform/http-contract.md#errors) owns the error body, the codes and the status of each condition.

- Keep one table from code to status and title. `satisfies Record<ErrorCode, Definition>` makes the compiler reject a missing entry.
- Core code throws an `AppError` with a code. It never names an HTTP status.
- Keep cancellation, deadline and dependency failure apart. Each has its own code.
- An unknown error becomes a generic 500. Log it once.

See [problems.ts](../reference/exampleservice/src/api/problems.ts).

### Pino Logging

Copy [logger.ts](../reference/exampleservice/src/telemetry/logger.ts). It writes the fields that the [operations contract](../../platform/operations.md#logs) defines. [Observability](../operations/observability.md) explains the wiring.

- Configure redaction when you create the logger. It is a second defense. Do not log requests, configuration or rows in the first place.
- Core code accepts no Pino type. An adapter may accept `Logger`.
- Log `errorFields(error)`, not the error object.

### Log Once And Act

Log at the boundary that retries, translates, drops, or terminates. Lower layers return or throw with context and `cause`. Do not log and rethrow at every layer.

Choose levels by operator action: debug for bounded diagnostics, info for lifecycle and material business milestones, warn for handled degradation, and error for failed operations.

Use a fixed message and structured fields. IDs may go in logs and traces; do not create high-cardinality metric attributes from them.

### Process Failures

Invalid startup configuration fails fast. `uncaughtException` and `unhandledRejection` are fatal: record a best-effort event, perform only bounded safe cleanup, and exit nonzero. Do not continue from an unknown process state.

## Common Mistakes And Forbidden Patterns

- Throwing strings, plain objects, or errors whose identity is only message text.
- Catching and returning a default value without an explicit fallback contract.
- Logging and rethrowing through multiple layers.
- Raw request bodies, headers, environment objects, database rows, or errors serialized wholesale.
- Dynamic log messages where a stable event and fields are required.
- Client-visible stack traces or internal dependency details.
- Continuing after an unhandled rejection or uncaught exception.

## Verification And Proof

- Mapping tests cover every public error type and safe unknown-error fallback.
- Cause chains survive wrapping and are visible only in internal telemetry.
- Tests capture logs and prove one event, correct level, stable fields, and redaction.
- Problem-details responses contain no stack, SQL, secret, or raw rejected payload.
- Cancellation and timeout produce distinct outcomes and telemetry.
- A controlled fatal-error smoke test exits nonzero after bounded cleanup.

Related: [async-and-cancellation.md](async-and-cancellation.md), [../services/http-services.md](../services/http-services.md), and [../operations/observability.md](../operations/observability.md).
