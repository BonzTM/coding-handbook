# Shared Constructs

Small modules that most services need, with one owner and a working copy each.

## Default Approach

Copy these from [`exampleservice`](../reference/exampleservice/) instead of writing them again. `./verify` keeps the copies in the references equal.

| Module | Owns | Do not let it become |
|---|---|---|
| [`config/`](../reference/exampleservice/crates/service/src/config/mod.rs) | flags, variables, validation | a place for defaults that others override |
| [`shutdown.rs`](../reference/exampleservice/crates/service/src/shutdown.rs) | signals, turned into "draining" and "stop" | a registry of cleanup callbacks |
| [`tasks.rs`](../reference/exampleservice/crates/service/src/tasks.rs) | the parts that run until the stop | a job scheduler |
| [`telemetry/`](../reference/exampleservice/crates/service/src/telemetry/mod.rs) | log format, panic hook, exporters | a wrapper around the `tracing` macros |
| [`auth/`](../reference/exampleservice/crates/service/src/auth/mod.rs) | token checks and signing keys | a place for permissions |
| [`metrics.rs`](../reference/exampleservice/crates/service/src/metrics.rs) | instruments and typed recording methods | a global |
| [`db/fault.rs`](../reference/exampleservice/crates/service/src/db/fault.rs) | database errors without data | a domain error |
| [`http/error.rs`](../reference/exampleservice/crates/service/src/http/error.rs) | the problem document | a second domain error |
| [`http/server.rs`](../reference/exampleservice/crates/service/src/http/server.rs) | accepting connections with limits | a web framework |
| [`backoff.rs`](../reference/exampleworker/crates/core/src/backoff.rs) | retry delays as a pure function | a retry framework |

### Assembly

`lib.rs` builds the program from top to bottom. It shows what exists and in which order it starts and stops.

- Pass dependencies as arguments. A dependency injection container adds nothing, because the compiler already reports a missing one.
- Group the dependencies of handlers in one `AppState` that is cheap to clone.
- Create each shared client once, at startup.

### Sharing Between Repositories

Copy first. Publish an internal crate only when three repositories carry the same code and must change it together. A shared crate couples releases and brings its dependencies into every consumer. If you publish one, give it one purpose, use SemVer with `cargo semver-checks`, and keep framework versions out of its public API.

### Test Support

- Put builders and fakes in `tests/it/support.rs`.
- When another crate needs them, use a `test-util` feature in the crate that owns the types.
- Keep an in-memory store in `core` when it is also the local development mode.

## Common Mistakes And Forbidden Patterns

- A `utils.rs`. Name the module after what it does.
- A telemetry wrapper with its own macros. It hides the source location and the field syntax.
- A `LazyLock` that holds a client, a pool, or settings.
- A helper with six boolean arguments for six callers.

## Verification And Proof

- A new contributor can follow startup and shutdown by reading `lib.rs` once.
- The first line of each shared module says what it owns.
