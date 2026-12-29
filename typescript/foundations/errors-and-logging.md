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
- A message carries no secret and no raw answer of a dependency.

### Boundary Mapping

The [HTTP contract](../../platform/http-contract.md#errors) owns the error body, the codes and the status of each condition. See [problems.ts](../reference/exampleservice/src/api/problems.ts).

- Keep one table from code to status and title. `satisfies Record<ErrorCode, Definition>` makes the compiler reject a missing entry.
- Core code throws a code. It never names an HTTP status.
- Keep cancellation, deadline and dependency failure apart. Each has its own code.
- An unknown error becomes a generic 500. Do not turn every exception into a 400, or a missing row into a 500.
- Never send a stack, SQL, a dependency URL, a schema detail or the rejected input.

### Logs

Copy [logger.ts](../reference/exampleservice/src/telemetry/logger.ts). It writes the fields of the [operations contract](../../platform/operations.md#logs).

- When you create the logger, configure redaction for authorization, cookies, tokens, passwords and connection strings. It is only a second defense. Do not log requests, headers, configuration, rows or payloads in the first place.
- Core code accepts no Pino type. An adapter may take a `Logger`. A reusable module takes a small interface of its own.
- Log `errorFields(error)`, not the error object.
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
- Log tests prove one record with the correct level, fields and redaction.
- Cancellation and timeout give different results.

Related: [HTTP services](../services/http-services.md) and [observability](../operations/observability.md).
