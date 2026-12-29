<!--
TEMPLATE -> repo root AGENTS.md
Fill in every <PLACEHOLDER>. Keep it short. Link to the handbook; do not repeat it.
-->

# AGENTS.md - <project-name> Contract

Rules for people and agents who change this repository. The full rules are in the Rust handbook (`<link or path to rust/AGENTS.md>`). This file can add rules. It cannot weaken the handbook's.

## Purpose

- This project is a <service | worker | command line tool | library>: <one line>.
- How to run it and every setting: [README.md](README.md).

## Invariants

- **Boundary**: `crates/core` has no adapter dependency. `deny.toml` enforces it.
- **Failure**: return `Result`. No `unwrap`, `expect`, or `panic!` outside tests.
- **Unsafe**: `unsafe_code = "forbid"`.
- **Cancellation**: every future can be dropped at any `.await` without leaving broken state.
- **Tasks**: every spawned task has an owner that waits for it.
- **Limits**: every outside call, queue, and body has one.
- **Configuration**: only `config.rs` reads the environment. Unsafe modes are explicit.
- **Authorization**: use cases in `core` check the caller first. Every query filters by tenant.
- **Dependencies**: a new crate answers the approval questions in the handbook.
- **Project-specific**: <rules that only this repository has, or "none">

## Change Routing

| If you change... | Start in | Read first |
|---|---|---|
| domain rules | `crates/core/` | handbook `foundations/data-modeling.md` |
| routes, middleware | `crates/service/src/http/` | handbook `services/http-services.md` |
| gRPC methods | `api/`, `crates/service/src/grpc/` | handbook `services/grpc-services.md` |
| queries, schema | `crates/service/src/db/`, `migrations/` | handbook `services/database.md` |
| events | `crates/service/src/messaging/` | handbook `services/eventing-and-messaging.md` |
| settings | `crates/service/src/config.rs`, `.env.example` | handbook `foundations/configuration.md` |
| startup, shutdown, tasks | `crates/service/src/lib.rs` | handbook `foundations/async-and-cancellation.md` |
| logs, metrics, traces | `telemetry.rs`, `metrics.rs` | handbook `operations/observability.md` |
| identity, secrets, input limits | the boundary module | handbook `operations/security.md` |
| a crate or the toolchain | `Cargo.toml`, `deny.toml` | handbook `recipes/bump-dependency.md` |
| <project-specific area> | `<path>` | `<doc>` |

Owners: [CODEOWNERS](.github/CODEOWNERS).

## Verification

```bash
make verify     # required for every change
make test-db    # also required when SQL or the schema changes; needs DATABASE_URL
```

If a check fails, fix it or report it. Do not call the change done.
