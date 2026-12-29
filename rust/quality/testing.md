# Testing

Which tests a Rust repository has, and what each one proves.

## Default Approach

Use `cargo test`. The type system already excludes uninitialized data, unhandled enum cases, and data races. Spend tests on behavior: rules, limits, failures, and concurrency.

### Test Types

| Test | Location | Proves |
|---|---|---|
| unit | `#[cfg(test)] mod tests` in the same file | private logic, parsers, calculations |
| domain | `crates/core/tests/` | use cases through the public API, with the in-memory store |
| adapter | `crates/service/tests/it/` | routes, status mapping, limits, tokens |
| database | `crates/service/tests/it/postgres.rs` | SQL, transactions, migrations, two database users |
| contract | `crates/service/tests/it/contract.rs` | the platform fixtures and the published document |
| process | `crates/service/tests/it/process.rs` | startup, logs, signals, exit status |
| documentation | examples in `///` comments | the public API works as written |
| property | next to the parser | behavior over a large input space |

### One Integration Test Binary

Each file directly under `tests/` becomes its own binary and links the whole dependency tree. Use one binary with modules instead:

```toml
[package]
autotests = false

[[test]]
name = "it"
path = "tests/it/main.rs"
```

### HTTP Tests

Call the router in process. No socket is needed.

```rust
let response = router.clone().oneshot(request).await?;
```

[`support.rs`](../reference/exampleservice/crates/service/tests/it/support.rs) wraps this in a small `App` type. Use a real socket only for connection behavior, as [`server.rs`](../reference/exampleservice/crates/service/tests/it/server.rs) does.

### Database Tests

Test SQL against the real engine. Do not use SQLite in place of PostgreSQL.

```rust
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_failed_create_does_not_consume_its_key(pool: PgPool) { ... }
```

- `#[sqlx::test]` creates an empty database for each test, applies the migrations, and drops it after success. Tests run in parallel without sharing data.
- `#[ignore]` keeps `make verify` free of a database. The tests still compile and still pass through Clippy.
- `make test-db` runs them, and `make test-integration` adds the check of the query metadata. CI runs it with a PostgreSQL container.
- A skipped test is not evidence. Report whether the database tests ran.
- A test that creates a role removes it, because a role outlives the database of the test.

### Test Doubles

Write a small fake that implements the consumer's trait. `MemoryStore` and `FaultyStore` cover most needs. A fake keeps working when you refactor, because it checks results and not calls.

`FaultyStore` fails in one chosen way: an error, a panic, or a wait that never ends. Three short variants prove the 503, 500, and 504 paths.

For an outside HTTP service, start a local `axum` server on port 0, as [`issuer.rs`](../reference/exampleservice/crates/service/tests/it/issuer.rs) does. `wiremock` is acceptable when many tests need scripted replies.

### Determinism

- Never sleep to wait for work. Wait for a signal, a line of output, or a state change, with a timeout around the wait.
- Pause time for anything that waits: `#[tokio::test(start_paused = true)]`.
- Bind to port 0. A fixed port fails when two runs overlap.
- Tests that share something outside the process, such as one stream of a broker, take turns with a `static` `tokio::sync::Mutex`.
- Tests in one binary run on several threads. Do not touch environment variables, the current directory, or a global subscriber.
- Do not assume that a port you just closed stays closed. Another test can take it.
- Read `CARGO_MANIFEST_DIR` at run time. `env!` keeps the folder of the first build, and checkouts that share a target folder then read each other's files.
- A test that reads the output of a child process blocks its thread. Give it a second worker thread when a client must answer meanwhile.
- Put a time limit around a wait that a defect could make endless. The test then fails and does not hang.
- Run a new concurrency test many times before you trust it:

```bash
for i in $(seq 50); do cargo test -q --test it server:: || break; done
```

### Property Tests

Use `proptest` for every function that parses outside input. Two properties find most defects:

- Decoding what you encoded returns the original value.
- Any input returns `Ok` or `Err` and never panics.

See [`page.rs`](../reference/exampleservice/crates/core/src/page.rs). When a case fails, `proptest` writes it to `proptest-regressions/`. Commit that file.

### Fuzzing

Use `cargo-fuzz` when a parser is complex, handles binary data, or contains `unsafe`. It needs a nightly toolchain, so run it on a schedule and not in the gate. Turn each crash into a normal test.

### Concurrency Tests

- Start the same request several times at once against the real database and count the effects. See `concurrent_retries_insert_one_widget` in [`postgres.rs`](../reference/exampleservice/crates/service/tests/it/postgres.rs).
- Safe Rust does not rule out race conditions between two transactions or two awaits.
- For hand-written lock-free code, use `loom`.

### Assertions

- `assert_eq!` and `assert!(matches!(...))` are enough. Add a message when a loop makes the failing case unclear.
- Compare errors by variant, never by text.
- Compare JSON responses as exact text once per type. Use `insta` when expected output is long, and review every snapshot change.

### Coverage

`make cover` uses `cargo llvm-cov`. It is not part of the gate. Use the report to find untested failure paths, not to reach a number.

These paths need tests: every domain rule, every error mapping, every parser, every authorization check. These do not: `main.rs`, derived traits, plain accessors.

### Test Runner

`cargo test` also runs documentation tests. If a large suite is slow, add `cargo-nextest`, and keep `cargo test --doc` beside it, because `cargo-nextest` does not run them.

## Common Mistakes And Forbidden Patterns

- A test that repeats the implementation and compares the two.
- A mock that returns what the assertion expects.
- `#[ignore]` with no reason, or on a test that fails.
- A shared fixture that every test changes.
- `#[should_panic]` without `expected`. It passes for the wrong panic.
- A retry around a flaky test. Find the race.
- Logs captured with a scoped subscriber in a parallel binary. See [../foundations/errors-and-logging.md](../foundations/errors-and-logging.md#verification-and-proof).

## Verification And Proof

```bash
make test        # default suite and documentation examples
make test-db     # needs DATABASE_URL
make cover       # report only
```

A change is proven when a test fails without it and passes with it. To check a test of a protection, remove the protection and run it.
