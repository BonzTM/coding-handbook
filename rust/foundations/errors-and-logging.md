# Errors And Logging

Error types, panic policy, and structured logging rules that keep failures actionable.

## Default Approach

Return `Result` for anything that can fail in normal operation. Add context where a layer knows something its caller does not. Log a failure once, where the program decides what to do about it.

### Choosing An Error Type

| Code | Error type | Reason |
|---|---|---|
| `core` and libraries | an enum or struct with `thiserror` | callers match on it |
| startup, `main`, and command line tools | `anyhow::Error` with `.context(...)` | nobody matches on it; a person reads it |
| an HTTP or gRPC handler | the transport's error type, built from the `core` error | one mapping to status and code |

Do not return `anyhow::Error` from a library. Callers cannot match on it.

### Designing An Error Enum

[`error.rs`](../reference/exampleservice/crates/core/src/error.rs) shows the shape.

- Name variants after outcomes the caller can act on: `NotFound`, `AlreadyExists`, `InProgress`. Do not name them after the library that failed.
- Wrap an infrastructure failure in one variant with a boxed `#[source]`. The domain then does not expose `sqlx::Error`, and the log still shows the cause.
- Write messages in lower case without a final period. Do not repeat the source's message. The logger prints the whole chain.
- Mark public error enums `#[non_exhaustive]`.
- Give one operation one error type. Avoid a single enum for the whole program, because its callers must handle variants that cannot occur.
- Never put a secret or personal data in an error. Errors travel to places you did not plan for.

### Propagating

- Use `?`. Write `From` for a conversion you need more than once, and `map_err` for a single conversion that adds information.
- Add context at a boundary: "load signing keys from <url>". Do not add it in every function.
- Do not discard the source with `map_err(|_| ...)`. The `map_err_ignore` lint reports it. When the source could leak a secret, use `.ok().context(...)` and say why in a comment, as [`db/mod.rs`](../reference/exampleservice/crates/service/src/db/mod.rs) does for the database URL.
- To ignore a result on purpose, write `drop(result)` with a comment that explains why it is safe.

### Panics

A panic means the program has a bug. It is not a way to report bad input.

- The lints reject `unwrap`, `expect`, `panic!`, `todo!`, and slice indexing outside tests.
- When a failure is truly impossible, restructure so the type shows it. If you cannot, use `#[expect(clippy::expect_used, reason = "...")]` with `expect("why this holds")`.
- Tests may panic freely.

At run time:

- HTTP and gRPC layers catch a panic per request and return an opaque 500. Other requests continue.
- A panic in a background task ends that task. The supervisor sees it through `JoinSet` and stops the process, so the platform restarts it. See [async-and-cancellation.md](async-and-cancellation.md#supervision).
- The panic hook writes the panic to the log with its location. Without the hook, it goes to standard error as plain text.
- Never use `catch_unwind` for control flow.

Alert on panics. Each one is a defect, even when the client only saw a 500.

### Structured Logging

Use `tracing`. Write one JSON object per line in production and text on a terminal.

```rust
warn!(attempt, delay = ?delay, "attempt failed; will retry");
```

- Keep the message constant and put values in fields. You can then search for the message.
- Record an error as a field with its type: `error = &error as &dyn std::error::Error`. The JSON output includes the source chain.
- Open one span per request or message and put `request_id`, route, and `trace_id` on it. Events inside the span carry them.
- Use `#[instrument(skip_all, fields(...))]` and name the fields you want. Without `skip_all` it records every argument, including secrets and large bodies.
- Do not install a subscriber in a library. Only the binary does that.

| Level | Meaning |
|---|---|
| `error` | the service failed and someone may need to act |
| `warn` | the service recovered or runs in an unsafe mode |
| `info` | lifecycle and one line per request |
| `debug` | detail for a developer, off in production |

A rejected request is `info`. The client's mistake is not your error.

### One Place Renders And Logs

Handlers return an error value. They do not log it. In [`http/error.rs`](../reference/exampleservice/crates/service/src/http/error.rs), the `render` layer logs each failure once and writes the response body. It also covers failures that no handler produced, such as a timeout, an oversized body, or an unknown route.

## Common Mistakes And Forbidden Patterns

- `Result<T, String>` or `Result<T, Box<dyn Error>>` in a public function.
- Matching on the text of an error.
- Logging an error and also returning it.
- `let _ = fallible();`. The `let_underscore_must_use` lint reports it.
- `.ok()` or `.unwrap_or_default()` that hides a failure nobody sees.
- `println!` or `dbg!` in a service.
- Values formatted into the message: `info!("created {id}")`.
- A `Debug` print of a request or configuration struct that holds a secret.

## Verification And Proof

- A test covers each mapping from a `core` error to a status and code.
- A test proves that a storage failure returns an opaque body and that the body omits the cause. See `server_faults_stay_opaque` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs).
- A process test reads the real log stream and checks its fields. See [`process.rs`](../reference/exampleservice/crates/service/tests/it/process.rs).

WARNING: Do not assert on logs by installing a scoped subscriber in a parallel test. `tracing` caches filter decisions for the whole process, so such tests fail at random. Run the binary and read its output.

## Where To Go Next

- Wire format of errors: [serialization.md](serialization.md#error-responses)
- Metrics and traces: [../operations/observability.md](../operations/observability.md)
- What must never be logged: [../operations/data-handling.md](../operations/data-handling.md)
