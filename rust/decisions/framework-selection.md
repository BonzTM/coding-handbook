# Framework Selection

The default crate for each concern, and the bar a new one must clear.

## Default Approach

Rust's standard library has no HTTP server, async runtime, serialization, or database client. Every service needs crates for these. Use the ones below, so that repositories look alike and upgrades are shared work. Use `std` for everything it covers.

### Approval Questions

Answer these in the pull request before you add a crate:

1. What does it do that `std` and the current crates cannot do well?
2. How much code would replace it? If the answer is under 50 clear lines, write them.
3. Is it maintained? Look at the last release, open issues, and the number of maintainers.
4. What does it bring? Read `cargo tree -p <crate>`. Look for C code, build scripts, procedural macros, and `unsafe`.
5. Does it support your toolchain, targets, and license policy?
6. Does it appear in a public API? Then its major versions become yours.
7. How would you remove it?

A crate outside the table, or an escalation in it, needs a decision record. See [architecture-decision-records.md](../../platform/process/decision-records.md).

## Default Choices By Concern

Exact versions live in the manifests of the [references](../reference/). They compile together. Copy them from there.

### Services

| Concern | Default | Acceptable escalation | Avoid |
|---|---|---|---|
| async runtime | `tokio` | none for services | mixing runtimes; `async-std`, whose maintainers have [discontinued it](https://docs.rs/crate/async-std/latest) |
| HTTP server | `axum` with `tower-http` | `actix-web` in a code base that already uses it | a framework that hides handlers behind macros |
| HTTP client | `reqwest` with `rustls` | `hyper` for a proxy | a client without timeouts |
| gRPC | `tonic`, `prost`, `protox` | `buf` for linting contracts | committed generated code |
| JSON | `serde`, `serde_json` | `simd-json` after a benchmark | `serde_json::Value` as a domain type |
| database | `sqlx` with PostgreSQL and compile-time checked queries | `diesel` when a team prefers a typed query builder; `sea-orm` for mostly create-read-update-delete work | hand-built SQL strings |
| migrations | `sqlx` migrations | none | schema changes by hand |
| configuration | `clap` with the `env` feature | `figment` or `config` when operators need layered files | reading variables across the code |
| request validation | checked constructors in `core` | `garde` for very large forms | validation attributes as the only domain rules |
| templates | `askama` | `minijinja` when templates load at run time | `format!` |
| sessions | `tower-sessions` with a SQL store | none | your own cookie format |
| OpenAPI | `utoipa` | none | a specification maintained by hand beside the code |
| in-process cache | `moka` | none | an unbounded map |
| shared cache | none | `redis` or `fred` | a cache the service cannot run without |
| rate limit | the gateway | `governor` | an unbounded map of keys |
| retries | a loop with the `Backoff` type from the worker | `backon` when many clients need different policies | a retry around a whole handler |
| circuit breaker | none | a small one of your own | adding one before a failure shows the need |
| messaging | the `Broker` trait with `async-nats` | see [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md#choosing-a-client) | a framework that hides acknowledgment |
| feature flags | a typed setting | an OpenFeature client | flags without an end date |

### Foundations

| Concern | Default | Acceptable escalation | Avoid |
|---|---|---|---|
| library errors | `thiserror` | a hand-written type | `anyhow` in a public API |
| application errors | `anyhow` | `eyre`, `miette` for rich terminal reports | mixing two of them |
| logs and spans | `tracing`, `tracing-subscriber` | none | `log` macros in new code; `println!` |
| traces | `opentelemetry`, `tracing-opentelemetry` | none | vendor agents without a decision |
| metrics | `opentelemetry` with OTLP | none; the platform decides | a global meter, a `/metrics` endpoint |
| time | `jiff`, `jiff-sqlx` | `chrono` or `time` where the code already uses it | two time crates in one crate |
| identifiers | `uuid` version 7 | `ulid` for an existing format | random version 4 as a primary key |
| money | integer minor units | `rust_decimal` for rates | floats |
| secrets | `secrecy` | none | `String` |
| TLS | `rustls` with `aws-lc-rs` | none | OpenSSL bindings |
| tokens | `jsonwebtoken` with `aws_lc_rs` | `openidconnect` for sign-in, without its default features | writing the checks yourself |
| password hashing | `password-auth` (Argon2id) | none | fast hashes |
| random numbers | `rand` | `getrandom` for raw bytes | a seeded generator for tokens |
| command line | `clap` | `lexopt` for a tiny binary | parsing arguments by hand |
| parallel CPU work | `rayon` | none | one thread per item |
| lazy values | `std::sync::LazyLock` | none | `once_cell`, `lazy_static` |
| async traits | `impl Future + Send` in the trait | `async-trait` when you need `dyn` | boxing every future |

### Tools And Tests

| Concern | Default | Acceptable escalation | Avoid |
|---|---|---|---|
| test runner | `cargo test` | `cargo-nextest` for a slow suite | |
| HTTP tests | `tower::ServiceExt::oneshot` | `wiremock` for scripted outside services | a fixed port |
| database tests | `#[sqlx::test]` | `testcontainers` when each run needs its own server | SQLite in place of PostgreSQL |
| test doubles | a small fake | `mockall` with a decision record | mocks that script every call |
| property tests | `proptest` | `cargo-fuzz` for complex or binary input | |
| snapshots | exact strings | `insta` for long output | snapshots accepted without reading |
| benchmarks | `criterion` | `divan` | one run before and one after |
| advisories and licenses | `cargo-deny` | `cargo-vet` for recorded audits | an advisory check outside the gate |
| unused dependencies | Cargo's own lint | none | `cargo-udeps`, `cargo-machete` |
| API compatibility | `cargo-semver-checks` | none | judging by eye |
| coverage | `cargo-llvm-cov` | none | a percentage as a goal |
| releases of tools | a CI workflow | `cargo-dist` | a build on a laptop |

### Linking And Allocation

| Concern | Default | Acceptable escalation |
|---|---|---|
| server binary | glibc on `distroless/cc` | musl on `distroless/static`, with `mimalloc` |
| command line tool | musl on Linux | glibc when a dependency needs it |
| allocator | the system's | `mimalloc` after a benchmark |

## Mandated Frameworks

If the requester names a framework that this table avoids, use it.

- Record that it was required and what the default would have been.
- Keep its types in the adapter crate. Add a `wrappers` rule in `deny.toml` so that `core` stays free of it.
- Every other rule still applies: error shape, limits, authorization in `core`, tests, and the gate.

## Common Mistakes And Forbidden Patterns

- A crate added because it was familiar from another language.
- `features = ["full"]` in a library.
- Two crates for one job.
- A dependency injection container.
- A crate pinned with `=` and no comment.
- A git dependency on a branch.
- A pre-release version in production without a decision record.
- A procedural macro crate that saves ten lines.

## Verification And Proof

- The pull request answers the approval questions.
- The `Cargo.lock` diff has been read.
- `make deny` passes without a new exception.
- A decision record exists for every departure from the tables. It says what would make you change the choice.
