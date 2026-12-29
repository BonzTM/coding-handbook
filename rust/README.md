# Rust Project Handbook

The default engineering contract for new Rust repositories: services, workers, command line tools, and libraries. It is not a language tutorial. It fixes the decisions that every project faces, so that projects look alike and new code starts from something that works.

## Start Here

- People: read this page, then the path for your project shape.
- Agents: read [AGENTS.md](AGENTS.md).
- In a hurry: copy a [reference project](reference/), rename it, and run `make verify`.

If Rust is new to you, read [The Rust Programming Language](https://doc.rust-lang.org/book/) first, and the [Tokio tutorial](https://tokio.rs/tokio/tutorial) before you write a service.

## Reading Paths

| You are building | Read | Working example |
|---|---|---|
| an HTTP service | [project-setup](foundations/project-setup.md), [crate-and-module-design](foundations/crate-and-module-design.md), [data-modeling](foundations/data-modeling.md), [errors-and-logging](foundations/errors-and-logging.md), [async-and-cancellation](foundations/async-and-cancellation.md), [http-services](services/http-services.md), [database](services/database.md) | [exampleservice](reference/exampleservice/) |
| pages for browsers | the HTTP path, then [web-apps](services/web-apps.md) | [exampleservice](reference/exampleservice/) for everything except templates |
| a gRPC service | [project-setup](foundations/project-setup.md), [crate-and-module-design](foundations/crate-and-module-design.md), [async-and-cancellation](foundations/async-and-cancellation.md), [grpc-services](services/grpc-services.md), [contracts-and-compatibility](foundations/contracts-and-compatibility.md) | [examplegrpc](reference/examplegrpc/) |
| an event worker | [project-setup](foundations/project-setup.md), [async-and-cancellation](foundations/async-and-cancellation.md), [eventing-and-messaging](services/eventing-and-messaging.md), [database](services/database.md), [resilience](operations/resilience.md) | [exampleworker](reference/exampleworker/) |
| a command line tool | [project-setup](foundations/project-setup.md), [errors-and-logging](foundations/errors-and-logging.md), [add-cli-command](recipes/add-cli-command.md) | [examplecli](reference/examplecli/) |
| a library | [project-setup](foundations/project-setup.md), [ownership-and-api-design](foundations/ownership-and-api-design.md), [contracts-and-compatibility](foundations/contracts-and-compatibility.md), [release-library-version](recipes/release-library-version.md) | [examplecli](reference/examplecli/), the `lib.rs` |

Everyone also reads [testing](quality/testing.md) and [linting](quality/linting.md). Services add [security](operations/security.md), [observability](operations/observability.md), and [deployment](operations/deployment.md) before the first release.

## Non-Negotiables

- The gate is `make verify`. It passes before every merge.
- `core` has no adapter dependency.
- Invalid values cannot be constructed.
- No `unwrap`, `expect`, or `panic!` outside tests. No `unsafe` in application crates.
- Every future can be dropped safely. Every task has an owner. Every wait has a limit.
- A service with no configuration refuses to start. Only `development` and `test` accept an unsafe mode.
- Use cases authorize their caller. Every query filters by tenant.
- Secrets never reach a log, an error, or `Debug` output.

## Default Stack

| Concern | Default |
|---|---|
| runtime | `tokio` |
| HTTP | `axum`, `tower-http` |
| gRPC | `tonic`, `prost` |
| database | PostgreSQL with `sqlx` and compile-time checked queries |
| serialization | `serde`, `serde_json` |
| configuration and arguments | `clap` |
| errors | `thiserror` in libraries, `anyhow` in programs |
| logs and traces | `tracing`, OpenTelemetry with OTLP |
| metrics | OpenTelemetry with OTLP |
| time | `jiff` |
| TLS and cryptography | `rustls`, `aws-lc-rs` |
| tests | `cargo test`, `proptest`, `#[sqlx::test]` |
| dependency policy | `cargo-deny` |

Reasons and alternatives: [decisions/framework-selection.md](decisions/framework-selection.md).

## What It Leaves Out On Purpose

Enterprise-ready does not mean every pattern on day one. These are absent from the defaults. Each needs a reason to come in:

- dependency injection containers, service locators, and base-class style trait hierarchies
- an ORM
- a crate for each layer
- command buses, event sourcing, and generic repositories
- circuit breakers and distributed caches
- macros that save a few lines
- nightly features

What remains is what production needs early: identity, limits, clean shutdown, safe retries, audit records, migrations, and telemetry. The HTTP example has all of them in two crates.

## Handbook Map

- [AGENTS.md](AGENTS.md): invariants, change routing, verification
- [maintainer-reference.md](maintainer-reference.md): architecture and reasons
- `foundations/`: setup, crate design, ownership, data modeling, errors, async, configuration, contracts, serialization, time, style, unsafe code
- `services/`: HTTP, gRPC, web pages, database, events, caching
- `quality/`: linting, testing, performance
- `operations/`: security, observability, resilience, deployment, releases
- `decisions/`: default crates and the reasons for them
- `recipes/`: steps for common changes
- `checklists/`: gates for projects, reviews, and releases
- `templates/`: files to copy
- `reference/`: four projects that compile and pass the gate
- [`platform/`](../platform/README.md): the values that every language shares, and how to plan, change, release, and operate a project
- [glossary.md](glossary.md), [CONTRIBUTING.md](CONTRIBUTING.md)

## Prerequisites

- [rustup](https://rustup.rs/). It installs the pinned toolchain when you first run Cargo in a project.
- A C compiler, `make`, and Bash. `aws-lc-rs` compiles C code.
- Docker, or another way to run PostgreSQL and NATS, for the integration tests.

The Makefile installs its other tools into `.tools/`. The first install compiles them and takes a few minutes on a small machine.

The gate targets Linux and macOS. The services use Unix signals, so they do not build on Windows without changes. `examplecli` contains no Unix-specific library code.

## Where To Go Next

- A new project: [checklists/new-project.md](checklists/new-project.md)
- A specific change: [recipes/README.md](recipes/README.md)
- Changing this handbook: [CONTRIBUTING.md](CONTRIBUTING.md)
