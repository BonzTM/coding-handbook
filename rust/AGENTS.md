# AGENTS.md - Rust Project Contract

The fast-path contract for people and agents who work in a Rust repository built from this handbook. Read it first. It holds the invariants, the routing table, and the verification bar.

## Purpose

- Use this file to decide where a change belongs and what proves it.
- Use [maintainer-reference.md](maintainer-reference.md) for architecture and reasons.
- Full lists: [recipes/README.md](recipes/README.md), [checklists/README.md](checklists/README.md), [templates/README.md](templates/README.md).
- A value that another service sees, such as a JSON body, an event, a log field, a port, or a deadline, belongs to [platform/](../platform/AGENTS.md). It wins over this handbook.

## Source Of Truth

- This file is the fast path. The topic documents add detail. They do not weaken it.
- Working code is under `reference/`. Each project passes `make verify`. Copy the one that matches your shape:
  - [reference/exampleservice/](reference/exampleservice/): HTTP with PostgreSQL
  - [reference/examplegrpc/](reference/examplegrpc/): gRPC with mutual TLS and access tokens
  - [reference/exampleworker/](reference/exampleworker/): event consumer and outbox relay with NATS and PostgreSQL
  - [reference/examplecli/](reference/examplecli/): command line tool and library
- If a document and a reference disagree, the reference is probably right, because it compiles. Fix the document.
- Crate versions come from the reference manifests, never from memory. Rust crates change quickly, and an API you remember may be gone.

## Fast Path

1. Find the project shape in [README.md](README.md). For a new project, complete [spec-intake.md](../platform/process/spec-intake.md) first.
2. Find the change in [Change Routing](#change-routing).
3. Read the document in the "Start Here" column.
4. Make the change with the defaults. A departure needs a decision record.
5. Run the narrow test first, then `make verify`.

## Repo-Wide Invariants

- **Shape**: services and workers have a `core` crate and a `service` crate. Tools and libraries have one package. Behavior lives in a library target.
- **Boundary**: `core` depends on no web framework, driver, or async runtime. The compiler and `deny.toml` enforce it.
- **Toolchain**: `rust-toolchain.toml` names an exact stable version. New code uses the 2024 edition. `Cargo.lock` is committed.
- **Valid by construction**: outside input becomes a checked type at the boundary. Fields that carry a rule are private.
- **Failure**: fallible functions return `Result` with a typed error in `core` and libraries. `anyhow` is for startup and tools. No `unwrap`, `expect`, `panic!`, or indexing outside tests.
- **Unsafe**: application crates set `unsafe_code = "forbid"`. Any `unsafe` needs its own crate and a decision record.
- **Cancellation**: a future can be dropped at any `.await`. That must leave consistent state.
- **Tasks**: every spawned task has an owner that waits for it. A service loop runs until it is told to stop. If it ends early, the process stops.
- **Limits**: every outside call, queue, body, connection count, and retry has a limit. One exception: the check for the end of an outage repeats until it succeeds.
- **Configuration**: one module reads flags and environment variables. A bad value stops startup. An unsafe mode is explicit, and only `development` and `test` accept it. One exception: `TLS_MODE=plaintext` behind a mesh.
- **Authorization**: the transport checks the role before it reads the request, and each use case checks it again. Every query filters by tenant.
- **Logs**: `tracing` with fields. Each failure is logged once. No secret, no personal data, and no text of a library error that can quote data.
- **Tests**: each behavior change has a test that fails without it. SQL is tested against PostgreSQL.
- **Lints**: warnings fail the gate. A suppression uses `#[expect(..., reason = "...")]` on the smallest item.
- **Dependencies**: a new crate answers the [approval questions](decisions/framework-selection.md#approval-questions).

## Change Routing

Start Here is what you read and change first. Also Update is what usually moves with it. Verify Or Confirm is the proof.

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| New repository | [reference/](reference/), [checklists/new-project.md](checklists/new-project.md), [templates/](templates/) | governance files, CI, `deny.toml` | `make verify` from a clean clone |
| Scope and requirements before a build | [spec-intake.md](../platform/process/spec-intake.md) | open questions, decision records | each question is answered, asked, or given a stated default |
| Toolchain, edition, workspace layout, profiles | `rust-toolchain.toml`, `Cargo.toml`, [foundations/project-setup.md](foundations/project-setup.md) | `rust-version`, `Dockerfile` | `make verify` |
| Crate boundary, module layout, traits, visibility | [foundations/crate-and-module-design.md](foundations/crate-and-module-design.md), [recipes/add-workspace-crate.md](recipes/add-workspace-crate.md) | `deny.toml`, `CODEOWNERS` | `make lint`, `make deny`, `cargo tree -p <crate> --depth 1` |
| Borrowing, cloning, sharing, function signatures | [foundations/ownership-and-api-design.md](foundations/ownership-and-api-design.md) | callers, documentation examples | `make lint`, `make test` |
| Domain rules, newtypes, enums, state | `crates/core/`, [foundations/data-modeling.md](foundations/data-modeling.md) | wire types, row mapping | tests in `crates/core/tests/` |
| Error types, panics, log fields | [foundations/errors-and-logging.md](foundations/errors-and-logging.md) | status mapping, dashboards | mapping tests, opaque 5xx test |
| Tasks, cancellation, shutdown | `lib.rs`, [foundations/async-and-cancellation.md](foundations/async-and-cancellation.md), [recipes/add-background-worker.md](recipes/add-background-worker.md) | grace period, metrics | cancellation test, process test with SIGTERM |
| Time, clocks, schedules | [foundations/time.md](foundations/time.md), [recipes/add-scheduled-job.md](recipes/add-scheduled-job.md) | the clock in tests | tests with a fixed clock or paused time |
| Settings and feature flags | `config/`, [foundations/configuration.md](foundations/configuration.md), [recipes/add-config-key.md](recipes/add-config-key.md) | `.env.example`, README, manifests | parser tests, `check-config`, `--help` equals `.env.example` |
| JSON shapes and decoding | [foundations/serialization.md](foundations/serialization.md) | API documentation, clients | exact-text tests, malformed and oversized input |
| Published API, schema, event, or crate interface | [foundations/contracts-and-compatibility.md](foundations/contracts-and-compatibility.md), [recipes/deprecate-and-remove-contract.md](recipes/deprecate-and-remove-contract.md) | changelog, clients | compatibility review, `cargo semver-checks` for a crate |
| HTTP route | `http/`, [services/http-services.md](services/http-services.md), [recipes/add-http-endpoint.md](recipes/add-http-endpoint.md) | use case in `core`, error codes, `api/openapi.json` | router tests, tenant and role tests, `make openapi-breaking` |
| HTTP middleware, limits, headers | `http/mod.rs`, `http/protect.rs`, [recipes/add-http-middleware.md](recipes/add-http-middleware.md) | layer order, metrics | router test, dropped-request test |
| Retry-safe create request | [recipes/add-idempotent-write.md](recipes/add-idempotent-write.md) | key table, purge task | concurrent test against PostgreSQL |
| Pages, forms, sessions | [services/web-apps.md](services/web-apps.md) | security headers, templates | escaping, cross-site, and cookie tests |
| gRPC method or contract | `api/`, [services/grpc-services.md](services/grpc-services.md), [recipes/add-grpc-method.md](recipes/add-grpc-method.md) | status mapping, health | client tests, TLS test |
| Query or transaction | `db/`, [services/database.md](services/database.md), [recipes/add-database-feature.md](recipes/add-database-feature.md) | `.sqlx/`, in-memory store | `make test-integration` |
| Database schema | `migrations/`, [recipes/add-migration.md](recipes/add-migration.md) | `.sqlx/`, changelog, rollout plan | apply, revert, and reapply test |
| Event consumer | `messaging/`, [services/eventing-and-messaging.md](services/eventing-and-messaging.md), [recipes/add-event-consumer.md](recipes/add-event-consumer.md) | runbook, dead letters | duplicate, five-failure, and outage tests |
| Event publisher | [recipes/add-event-publisher.md](recipes/add-event-publisher.md) | outbox table, schema | rollback test, order test |
| Outbound HTTP or gRPC client | [recipes/add-external-client.md](recipes/add-external-client.md), [operations/resilience.md](operations/resilience.md) | settings, trait in `core` | tests with a local server: retry, deadline, private address |
| Timeouts, retries, load shedding | [operations/resilience.md](operations/resilience.md) | settings, metrics, runbook | overload test |
| Cache | [services/caching.md](services/caching.md) | invalidation, metrics | one-load test, tenant test |
| Command or flag | [recipes/add-cli-command.md](recipes/add-cli-command.md) | README, changelog | tests of the built binary |
| Logs, traces, probes | `telemetry/`, [operations/observability.md](operations/observability.md) | dashboards | process test, `/readyz` with storage down |
| Metric | `metrics.rs`, [recipes/add-metric.md](recipes/add-metric.md) | dashboard or alert | test of the exported series |
| Identity, secrets, input limits, cryptography | [operations/security.md](operations/security.md) | [checklists/security-review.md](checklists/security-review.md), runbook | negative tests, `make deny` |
| Audit records | `http/audit.rs`, `grpc/audit.rs`, [operations/security.md](operations/security.md#audit-logging) | retention, access to the store | process test of the audit records |
| Personal data, retention, deletion | [data-handling.md](../platform/process/data-handling.md) | inventory, deletion paths | redaction and deletion tests |
| `unsafe` or a C library | [foundations/unsafe-and-ffi.md](foundations/unsafe-and-ffi.md) | decision record, own crate, `CODEOWNERS` | Miri |
| Speed or memory | [quality/performance.md](quality/performance.md) | benchmark | results before and after |
| New, updated, or removed crate | [decisions/framework-selection.md](decisions/framework-selection.md), [recipes/bump-dependency.md](recipes/bump-dependency.md) | `Cargo.lock`, `deny.toml` | `make deny`, answers to the approval questions |
| Lint policy | [quality/linting.md](quality/linting.md) | templates, all references | `make verify` in each reference |
| Test strategy | [quality/testing.md](quality/testing.md) | CI jobs | the test fails without the change |
| Naming, comments, documentation | [foundations/style-and-review.md](foundations/style-and-review.md) | examples | `make doc`, `make lint` |
| Shared modules | [foundations/shared-constructs.md](foundations/shared-constructs.md) | callers | each module states what it owns |
| Container, manifests, rollout | [operations/deployment.md](operations/deployment.md), [templates/Dockerfile](templates/Dockerfile) | grace periods, resources | image runs, stops with 0 |
| CI, gate, release automation | [operations/ci-and-release.md](operations/ci-and-release.md) | `Makefile`, workflows | a deliberate failure is rejected |
| Library release | [recipes/release-library-version.md](recipes/release-library-version.md), [checklists/release.md](checklists/release.md) | changelog, tag | `cargo semver-checks`, `make msrv` |
| Objectives, alerts, runbooks | [operability.md](../platform/process/operability.md), [templates/runbook.md](templates/runbook.md) | dashboards | each alert has a runbook entry |
| Decision that is hard to reverse | [decision-records.md](../platform/process/decision-records.md) | the project's `decisions/` | record accepted before the merge |
| Commits, branches, changelog | [git-workflow.md](../platform/process/git-workflow.md) | `CHANGELOG.md` | review |
| Ownership transfer | [handoff.md](../platform/process/handoff.md) | `CODEOWNERS`, access | the new owner runs the gate alone |

## Working Norms

- Make small changes. Match the code around you.
- Read the compiler's message to the end. It often contains the fix.
- When the borrow checker objects, look for two owners before you add a clone, an `Arc`, or a lifetime.
- Check an unfamiliar API with `cargo doc --open` or in `~/.cargo/registry/src`. Do not guess.
- Add no trait, generic, macro, or crate for a future need.
- `core` decides, `http`, `grpc`, and `messaging` translate, and `db` owns SQL. Move a rule that sits in an adapter.
- Report what you ran. "The gate passed" is not true if the change touched SQL and the integration tests were skipped.

## Baseline Verification

| Goal | Command |
|---|---|
| lock file matches the manifests | `make lock-check` |
| format | `make fmt-check` |
| lints and unused dependencies | `make lint` |
| unit, integration, and documentation tests | `make test` |
| documentation builds without broken links | `make doc` |
| advisories, licenses, banned crates, sources | `make deny` |
| binaries compile | `make build` |
| all of the above, in order | `make verify` |
| queries, storage, and broker | `make test-integration`, with `DATABASE_URL`, and `NATS_URL` for a worker |
| published HTTP contract | `make openapi`, `make openapi-breaking` |
