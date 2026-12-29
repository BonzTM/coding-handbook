# Errors And Logging

Error types, panics, and structured logs that keep failures actionable.

## Default Approach

Return `Result` for anything that can fail in normal operation. Add context where a layer knows something its caller does not. Log a failure once, where the program decides what to do about it.

### Choosing An Error Type

| Code | Error type | Reason |
|---|---|---|
| `core` and libraries | an enum or struct with `thiserror` | callers match on it |
| startup, `main`, command line tools | `anyhow::Error` with `.context(...)` | a person reads it |
| an HTTP or gRPC handler | the transport's error type, built from the `core` error | one mapping to status and code |

Do not return `anyhow::Error` from a library. Callers cannot match on it.

### Designing An Error Enum

[`error.rs`](../reference/exampleservice/crates/core/src/error.rs) shows the shape.

- Name variants after outcomes the caller can act on: `NotFound`, `NameTaken`, `InProgress`. Do not name them after the library that failed.
- Wrap an infrastructure failure in one variant with a boxed `#[source]`. The domain then does not expose `sqlx::Error`.
- Write messages in lower case without a final period. Do not repeat the message of the source. The logger prints the whole chain.
- Mark public error enums `#[non_exhaustive]`.
- Give one operation one error type. The callers of a single enum for the whole program must handle variants that cannot occur.

### Keep Data Out Of Errors

The text of a library error can quote data: the value that PostgreSQL refused, the token that did not parse, the JSON value of a wrong type. Errors reach logs, traces, dead letters, and dashboards.

- Convert a database error to [`DbFault`](../reference/exampleservice/crates/service/src/db/fault.rs) where it enters the program. It keeps the SQLSTATE and the constraint.
- Give a token failure one of a few fixed reasons. See [`auth/mod.rs`](../reference/exampleservice/crates/service/src/auth/mod.rs).
- Call `without_url()` on an error of `reqwest` when the URL can hold an identifier.
- Do not use the text of a `JoinError`. It holds the message of the panic.

### Propagating

- Use `?`. Write `From` for a conversion you need more than once, and `map_err` for one that adds information.
- Add context at a boundary, such as "load the signing keys", not in every function.
- Do not discard the source with `map_err(|_| ...)`. The `map_err_ignore` lint reports it. When the source can quote data, use `.ok().context(...)` and say why in a comment.
- To ignore a result on purpose, write `drop(result)` with the reason in a comment.

### Panics

A panic means a bug. It is not a way to report bad input.

- The lints reject `unwrap`, `expect`, `panic!`, `todo!`, and slice indexing outside tests. Tests may panic.
- When a failure is truly impossible, restructure so that the type shows it. If you cannot, use `#[expect(clippy::expect_used, reason = "...")]`.
- HTTP and gRPC layers catch a panic per request and return an opaque answer. Other requests continue.
- A panic in a long-running task stops the process, so the platform restarts it. See [supervision](async-and-cancellation.md#supervision).
- The panic hook writes a JSON record with the location. Without it, the panic goes to standard error as plain text. The hook logs only a literal message, because a formatted one can hold any value.
- Never use `catch_unwind` for control flow.
- Alert on panics. Each one is a defect, even when the client only saw a 500.

### Structured Logging

Use `tracing`: JSON lines in production, text on a terminal. The [platform](../../platform/operations.md#logs) owns the field names.

```rust
error!(error_type = "storage", error = &error as &dyn Error, "purge failed; will retry");
```

- Keep the message constant and put values in fields. You can then search for the message.
- Pass an error as `&dyn Error`. The JSON layer writes it with its sources as `error_message`. Add `error_type`.
- Open one span per request or message with `request_id` or `event_id`. Records inside carry its fields.
- Use `#[instrument(skip_all, fields(...))]`. Without `skip_all`, it records every argument.
- Only the binary installs a subscriber, never a library.

| Level | Meaning |
|---|---|
| `error` | the service failed and someone may need to act |
| `warn` | the service recovered, or runs in an unsafe mode |
| `info` | lifecycle, and one line per request |
| `debug` | detail for a developer, off in production |

A rejected request is `info`. The client's mistake is not your error.

## Common Mistakes And Forbidden Patterns

- `Result<T, String>` or `Result<T, Box<dyn Error>>` in a public function.
- Matching on the text of an error.
- Logging an error and also returning it.
- `let _ = fallible();`. The `let_underscore_must_use` lint reports it.
- `.ok()` or `.unwrap_or_default()` that hides a failure nobody sees.
- `println!` or `dbg!` in a service.
- Values formatted into the message: `info!("created {id}")`.
- A `Debug` print of a request or a configuration that holds a secret.

## Verification And Proof

- A test covers each mapping from a `core` error to a status and code.
- `server_faults_stay_opaque` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs) proves that the body omits the cause.
- `a_database_error_names_its_code_and_no_data` in [`postgres.rs`](../reference/exampleservice/crates/service/tests/it/postgres.rs) sends a marked value and does not find it in the error.
- [`process.rs`](../reference/exampleservice/crates/service/tests/it/process.rs) reads the real log and checks its fields.

WARNING: Do not assert on logs with a scoped subscriber in a parallel test of the service. `tracing` caches filter decisions for the whole process, so such tests fail at random. Run the binary and read its output.
