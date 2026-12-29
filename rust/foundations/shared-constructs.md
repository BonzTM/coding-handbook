# Shared Constructs

Small modules that most services need. Each one has a single owner and a working copy in the references.

## Default Approach

Copy these from [`exampleservice`](../reference/exampleservice/) instead of writing them again. They are short on purpose. Edit them to fit.

| Module | Owns | Do not let it become |
|---|---|---|
| [`config.rs`](../reference/exampleservice/crates/service/src/config.rs) | flags, environment variables, validation | a place for defaults that other modules override |
| [`shutdown.rs`](../reference/exampleservice/crates/service/src/shutdown.rs) | turning signals into one cancellation token | a registry of cleanup callbacks |
| [`telemetry.rs`](../reference/exampleservice/crates/service/src/telemetry.rs) | the subscriber, the panic hook, the trace exporter | a wrapper around `tracing` macros |
| [`metrics.rs`](../reference/exampleservice/crates/service/src/metrics.rs) | the registry and typed recording methods | a global that any module can reach |
| [`http/error.rs`](../reference/exampleservice/crates/service/src/http/error.rs) | the error body and its rendering | a second domain error type |
| [`http/server.rs`](../reference/exampleservice/crates/service/src/http/server.rs) | accepting connections with limits | a web framework |
| [`backoff.rs`](../reference/exampleworker/crates/core/src/backoff.rs) | retry delays as a pure function | a retry framework |

### Assembly

`lib.rs` builds the program from top to bottom. Read it to learn what exists and in which order it starts and stops.

- Pass dependencies as arguments. Do not add a dependency injection container. The compiler already reports a missing one.
- Group handler dependencies in one `AppState` struct that is cheap to clone.
- Create each shared client once, at startup.

### Sharing Between Repositories

Copy first. Publish an internal crate only when three repositories carry the same code and must change it together. A shared crate couples release schedules and pulls its dependencies into every consumer.

If you publish one:

- Give it one purpose and a name that states it.
- Version it with SemVer and run `cargo semver-checks`.
- Keep your framework versions out of its public API.

### Test Support

- Put builders and fakes in `tests/it/support.rs`.
- When another crate needs them, put them behind a `test-util` feature in the crate that owns the types.
- Keep an in-memory store in `core` when it doubles as a local development mode.

## Common Mistakes And Forbidden Patterns

- A `utils.rs`. Name the module after what it does.
- A shared crate created for two callers.
- A telemetry wrapper with its own macros. It hides the source location and field syntax.
- A `LazyLock` that holds a client, a pool, or settings.
- A helper that takes six boolean arguments because it serves six callers.

## Verification And Proof

- A new contributor can follow startup and shutdown by reading `lib.rs` once.
- Each shared module states what it owns in its first line.
- No module outside `config.rs` reads the environment.
