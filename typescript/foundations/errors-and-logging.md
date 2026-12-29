# Errors And Logging

Typed failures and structured logs.

## Default Approach

Model expected outcomes, throw typed errors for the rest, and log once where somebody can act.

### Errors

- Keep one closed list of codes. Each `AppError` has a code, a safe message and an optional `cause`. See [errors.ts](../reference/exampleservice/src/core/errors.ts).
- Return a discriminated union for a business alternative that every caller must handle. Throw for infrastructure and invariant failures.
- Never make a caller parse the message text.
- A caught value is `unknown`. Narrow it with `instanceof`.
- Keep `cause` when you wrap an error.
- An error whose text you write extends [ServiceError](../reference/exampleservice/src/core/service-error.ts). Its text names no value, no secret and no raw answer of a dependency.

### Boundary Mapping

The [HTTP contract](../../platform/http-contract.md#errors) owns the error body, the codes and the status of each condition. See [problems.ts](../reference/exampleservice/src/api/problems.ts).

- Keep one table from code to status and title. `satisfies Record<ErrorCode, Definition>` makes the compiler reject a missing entry.
- Core code throws a code. It never names an HTTP status.
- Keep cancellation, deadline and dependency failure apart. Each has its own code.
- An unknown error becomes a generic 500. Do not turn every exception into a 400, or a missing row into a 500.
- Never send a stack, SQL, a dependency URL, a schema detail or the rejected input.

### Logs

Copy [logger.ts](../reference/exampleservice/src/telemetry/logger.ts). It writes the fields of the [operations contract](../../platform/operations.md#logs).

- Log an object that a mapping function builds from the allowed fields. Never log a row, a request or a domain object.
- When you create the logger, configure redaction for authorization, cookies, tokens, passwords and connection strings. It masks only the paths that you list, so it is a second defense.
- Core code accepts no Pino type. An adapter may take a `Logger`. A reusable module takes a small interface of its own.
- Log `errorFields(error)`, not the error object. The text of a `pg`, Zod or `JSON.parse` error can quote data. The function writes the text of a `ServiceError` only. For every other error it writes the type, the code, the constraint and the failed paths, with stack frames and no text.
- Pino writes `message` and `stack` when a library logs an error object. The `err` serializer and the `logMethod` hook of the logger replace both.
- Use a fixed message and put values in fields. IDs may go in logs and traces, not in metric attributes.

### Log Once

- Log at the boundary that retries, translates, drops or ends the work. Lower layers add `cause` and throw.
- Choose the level by the action of an operator:

| Level | Use |
|---|---|
| `debug` | bounded diagnostics |
| `info` | lifecycle and business milestones |
| `warn` | a degradation that the code handled |
| `error` | a failed operation |

- Invalid configuration stops the start. A process-level failure is fatal. See [async and cancellation](async-and-cancellation.md#process-failures).

## Common Mistakes And Forbidden Patterns

- A thrown string or plain object.
- A default value in a `catch` without a documented fallback.
- A log and a rethrow in each layer.

## Verification And Proof

- Mapping tests cover every public code and the unknown error. No body contains a stack, SQL, a secret or the rejected input.
- `cause` survives each wrap and appears only in internal telemetry.
- Log tests prove one record with the correct level, fields and redaction. An error with a marked value leaves the value in no log and no span.
- Cancellation and timeout give different results.

Related: [HTTP services](../services/http-services.md) and [observability](../operations/observability.md).
