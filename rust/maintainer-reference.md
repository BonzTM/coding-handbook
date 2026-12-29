# Maintainer Reference

The slower path: architecture, lifecycle, and the reasons behind the rules in [AGENTS.md](AGENTS.md).

## Architecture

```text
            requests, messages, flags
                      |
   +------------------v-------------------+
   | service crate                        |
   |  config/   lib.rs   telemetry/       |
   |  http/  grpc/  messaging/  db/       |
   +------------------+-------------------+
                      | calls use cases, implements traits
   +------------------v-------------------+
   | core crate                           |
   |  types, rules, use cases, traits     |
   +--------------------------------------+
```

Dependencies point down. `core` defines the traits it needs. The `service` crate implements them and passes them in.

### Why Two Crates

Module boundaries depend on reviewers. A crate boundary depends on the compiler. The most valuable boundary in a service is the one around its rules, so that one is a crate. Everything else is a module, because more crates cost build configuration and public interfaces that nobody needs yet.

### Why Generics For Storage

The store is chosen once, at startup. A generic parameter gives static dispatch and needs no boxed futures. The cost is `<S: WidgetStore>` on each handler. `dyn` would remove it, but async methods in a `dyn` trait need the `async-trait` crate and an allocation per call.

### Why Authorization In `core`

A check in the router can be forgotten when a route is added. A use case that takes `&Principal` cannot be called without one. The transport checks the role too, before it reads the request, as the [platform order](../platform/http-contract.md#middleware-order) demands. If a route misses that check, the use case still refuses the caller.

## Module Map

| Area | Owns | Must not own |
|---|---|---|
| `core` | types, rules, use cases, storage traits | I/O, wire formats, clocks, random values |
| `lib.rs` | assembly, supervision, draining | business rules |
| `config/` | flags, environment, validation | defaults that others override |
| `http`, `grpc` | decoding, status mapping, limits | SQL, rules |
| `messaging` | delivery, retries, dead letters | the meaning of an event |
| `db` | SQL, transactions, row mapping | HTTP or gRPC types |
| `telemetry/`, `metrics.rs` | log format, exporters, instruments | decisions about what a request means |

## Lifecycle

1. Parse arguments. A usage error or a malformed value exits with 2 and names the flag.
2. Validate settings together. A missing or contradictory one exits with 1 and names the variable.
3. Install the signal handlers, the log, and the panic hook.
4. Connect to the database. A missing one stops startup. The signing keys can arrive later, and `/readyz` returns 503 until then.
5. Bind listeners. Log the address.
6. Work until the first signal, or until a supervised part ends.
7. Report "not ready", and accept work for the drain delay.
8. Drain within the grace period.
9. Close the pool. Flush the telemetry. Exit with 0, or with 1 if work was cut short.

## Three Ideas That Carry The Design

**Types carry the rules.** A `WidgetId` that exists is valid. A `Principal` that exists was authenticated. An `AuthConfig::Tokens` has all of its parts. Code that receives them needs no checks and no error path.

**Ownership carries the protocol.** `ack(self)` happens at most once. A dropped transaction rolls back. A dropped delivery is redelivered. A dropped request is still recorded. The safe result is the one you get when nobody remembers to do anything.

**Everything has a limit.** Connections, bodies, waits, retries, locks, and shutdown. The limits nest, so the inner one always fires first and gives the more exact error.

## Test Taxonomy

| Test | Speed | Needs | In the gate |
|---|---|---|---|
| unit, domain, property | milliseconds | nothing | yes |
| router | milliseconds | nothing | yes |
| socket, process | under a second | loopback | yes |
| database | about a second | PostgreSQL | separate CI job |
| Miri, fuzzing | minutes | nightly | scheduled |
| load | minutes to hours | an environment | before a launch |

## Why These Tools

- **`CARGO_BUILD_WARNINGS=deny` instead of `-D warnings`.** It keeps the build cache and also covers Cargo's lints.
- **`cargo deny` as an architecture test.** The compiler rejects an import of an undeclared crate. `wrappers` rejects the declaration.
- **Checked SQL instead of an ORM.** The SQL stays visible, and the build fails when it does not match the schema.
- **`clap` for settings.** One attribute defines the name, the type, the default, and the help text.
- **The OpenTelemetry meter as a value.** A test reads its own instruments from memory, and nothing depends on a global.
- **Our own JSON log layer.** The formatter of `tracing-subscriber` nests the fields of a span, and every language needs one shape.
- **`jiff`.** It separates instants, zoned times, and civil dates, so mixing them does not compile.
- **One crypto provider.** Two providers in one build make `rustls` fail at run time.
- **`cargo test` instead of `cargo-nextest`.** It needs no install and runs documentation tests.
- **Tools in `.tools/`.** Two repositories can use different versions.

## Failure Modes

| Symptom | Likely cause | First step |
|---|---|---|
| requests hang under load, with idle CPU | the pool is empty, or something blocks the runtime | look at `db.client.connection.count`; search for `std::fs` and blocking clients |
| one CPU at 100%, other tasks slow | a long computation in an async task | move it to `spawn_blocking` |
| memory grows without limit | an unbounded channel, map, or task set | look for `unbounded_channel` and detached tasks |
| shutdown ends with "work in flight" | a loop ignores the token, or a request is longer than the grace period | compare the limits; check each part in `lib.rs` |
| `future cannot be sent between threads safely` | a guard or `Rc` lives across an `.await` | read the note that names the value; end its scope earlier |
| a handler does not satisfy `Handler` | an extractor is in the wrong order, or a type is not `Send` | add `#[axum::debug_handler]`; put the body extractor last |
| no traces or metrics arrive | mismatched `opentelemetry` versions, or no flush at exit | `cargo tree --duplicates` |
| a clean stop takes several seconds longer than the drain | work in `spawn_blocking`, which the runtime waits for | use a plain thread for work that must not delay the exit |
| tests read the files of another checkout | `env!("CARGO_MANIFEST_DIR")` and a shared target folder | read the variable at run time |
| `no cached data for this query` | a query changed without new metadata | `make sqlx-prepare` |
| rustls panics about a provider | two crypto providers in the build | `cargo tree -i ring` |
| a test fails once in fifty runs | shared state, a reused port, or a log capture | see [quality/testing.md](quality/testing.md#determinism) |

## Primary Sources

- [The Rust Reference](https://doc.rust-lang.org/reference/), [The Cargo Book](https://doc.rust-lang.org/cargo/), [Rust release notes](https://doc.rust-lang.org/stable/releases.html)
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) from Microsoft
- [Tokio documentation](https://tokio.rs/) and [`axum` examples](https://github.com/tokio-rs/axum/tree/main/examples)
- [Secure Rust Guidelines](https://anssi-fr.github.io/rust-guide/) from ANSSI
- [The Rustonomicon](https://doc.rust-lang.org/nomicon/) and [The Rust Performance Book](https://nnethercote.github.io/perf-book/)
- [RustSec Advisory Database](https://rustsec.org/)

## Related

- Fast path: [AGENTS.md](AGENTS.md)
- Default crates: [decisions/framework-selection.md](decisions/framework-selection.md)
