<!-- Fill each <placeholder>. Then delete this comment. -->

# AGENTS.md - <app>

Rules for agents and reviewers in this repository. The [Rust handbook](<HANDBOOK_URL>/AGENTS.md) governs everything that this file does not mention. This file can add a rule. It cannot weaken one.

## Purpose

<One sentence: what the project does.> Shape: <HTTP service, gRPC service, worker, command line tool or library>.

## Project Rules

- <A rule that only this project has, such as a domain invariant or an external limit. Delete the line if there is none.>

## Change Routing

Find the row in the [handbook routing table](<HANDBOOK_URL>/AGENTS.md#change-routing), and read only the documents that it names. For a value that another service sees, such as a JSON body, an event, a log field or a port, also read the [platform contract](<HANDBOOK_URL>/../platform/AGENTS.md).

| Change | Code |
|---|---|
| domain rules, roles | `crates/core/` |
| routes, messages, status mapping | `crates/service/src/http/`, `src/grpc/`, `api/` |
| SQL, migrations, transactions | `crates/service/src/db/`, `migrations/` |
| events | `crates/service/src/messaging/`, `api/events/` |
| settings | `crates/service/src/config/`, `.env.example` |
| startup, shutdown, tasks | `crates/service/src/lib.rs`, `shutdown.rs`, `tasks.rs` |
| logs, metrics, traces | `crates/service/src/telemetry/`, `metrics.rs` |
| a crate or the toolchain | `Cargo.toml`, `deny.toml` |

## Verification

1. Run the narrowest test that proves the change.
2. Run `make verify`.
3. If the change touches SQL, run `make test-integration` with `DATABASE_URL`.
4. For a change of behavior, also use the running program with the `verify` skill of this project. List what you did not verify. See the [rules of evidence](<HANDBOOK_URL>/../platform/process/agent-verification.md#rules-of-evidence).
5. Report the commands and their results. If a check fails, fix it or say so.
