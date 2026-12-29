# AGENTS.md - Go Project Contract

Rules for an agent that builds or changes a Go project. Read this file for each task. Then read only what your routing row names.

## Fast Path

**New project**

1. Resolve [spec-intake.md](../platform/process/spec-intake.md).
2. Follow [checklists/new-project.md](checklists/new-project.md). It creates a working project with one command.
3. Replace the example domain with one feature at a time, with the rows below.

**Change to a project**

1. Read the `AGENTS.md` of the project.
2. Find the row in [Change Routing](#change-routing). Read the documents of the first column that you do not know yet.
3. Write the failing test. Make it pass. Run the gate.

Copy from the [reference](reference/) of the same shape before you write something new. When a sample in the prose differs from a reference, the reference is right.

## Source Of Truth

1. The instructions of the person that you work for.
2. The [platform contract](../platform/AGENTS.md), for each value that another service sees: JSON, tokens, events, logs, metrics, ports, deadlines.
3. The rules of the project.
4. This handbook.

A later source can add a rule. It cannot weaken an earlier one. If two rules conflict, say so.

## Invariants

- **Layout:** `cmd/` wires. `internal/core` decides. Adapters translate. The linter rejects an import against the [package map](foundations/package-design.md).
- **Context:** `ctx` is the first parameter of everything that waits. It carries the caller and the trace, not dependencies.
- **Errors:** wrap with `%w`, map once at the transport, log once where the error is handled.
- **Limits:** each body, call, retry, queue, page and goroutine has one.
- **Security:** authentication is on. Each use case checks a role. Each query filters by tenant. An unsafe setting stops the start.
- **Data:** writes that belong together share one transaction. An event goes through the outbox. A repeated request or message has one effect.
- **Compatibility:** the previous version runs with the new schema and contract.
- **Tests:** each change has a test that fails without it. SQL is tested on a real database.
- **Dependencies:** the standard library first. No `replace`, no cgo, no tool in the application module.
- **State:** no mutable package variable, no `init`.

## Change Routing

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| new project | `../platform/process/spec-intake.md`, `checklists/new-project.md` | `decisions/`, the runbook | the gate, the compose stack and both probes |
| HTTP route | `recipes/add-http-endpoint.md`, `services/http-services.md` | `api/openapi.yaml`, tests | contract tests, `make api-breaking` |
| HTTP middleware | `recipes/add-http-middleware.md` | the layer list in `server.go` | tests of the complete chain |
| HTML pages, sessions, CSRF | `services/web-apps.md` | templates, security headers | `Sec-Fetch-Site: cross-site` gets 403 |
| repeatable write | `recipes/add-idempotent-write.md` | contract, `idempotency_keys` | two equal requests, one effect |
| gRPC method | `recipes/add-grpc-method.md`, `services/grpc-services.md` | `.proto`, stubs | `make gen-check`, a call without a token |
| publish an event | `recipes/add-event-publisher.md`, `services/eventing-and-messaging.md` | `api/events/`, outbox | rollback leaves no event |
| consume an event | `recipes/add-event-consumer.md`, `services/eventing-and-messaging.md` | inbox, dead letters, runbook | duplicate, timeout, exhausted attempts |
| domain rule | `foundations/package-design.md` | the transports, when the result changes | unit tests of the use case |
| query, table, transaction | `recipes/add-database-feature.md`, `services/database.md` | `queries.sql`, generated code | `make integration` |
| schema change | `recipes/add-migration.md` | `CHANGELOG.md` | the previous version on the new schema |
| domain type, enum, identifier | `foundations/data-modeling.md` | wire type, column | an unknown value is refused |
| JSON body | `foundations/serialization.md` | contract | unknown and duplicate members |
| error or log record | `foundations/errors-and-logging.md` | `problem.go` or `errors.go` | one record for each failure |
| setting or feature flag | `recipes/add-config-key.md`, `foundations/configuration.md` | `.env.example`, manifests | a bad value stops the start |
| authentication, roles, tenancy | `operations/identity-and-access.md` | audit records | wrong token, missing role, other tenant |
| secret, file, command, outbound address | `operations/security.md`, `checklists/security-review.md` | runbook | a negative test |
| personal data, retention, deletion | `../platform/process/data-handling.md` | the list of places | the data is in no log |
| background task | `recipes/add-background-worker.md`, `foundations/context-and-concurrency.md` | `Process.Tasks` | a `synctest` test, `make race` |
| scheduled job | `recipes/add-scheduled-job.md` | `job_runs`, CronJob, runbook | two starts, one run |
| shutdown, goroutine, lock | `foundations/context-and-concurrency.md` | `internal/runtime` | `SIGTERM` during a request |
| time, zone, timeout | `foundations/time.md` | the clock parameter | tests in fake time |
| call to another system | `recipes/add-external-client.md`, `operations/resilience.md` | settings, runbook | a server that never answers |
| rate limit, overload, fallback | `operations/resilience.md` | contract, runbook | a load test above the capacity |
| metric, trace, probe | `operations/observability.md`, `recipes/add-metric.md` | dashboards, alerts | a test with a manual reader |
| objective, alert, runbook | `../platform/process/operability.md` | `docs/runbook.md` | each alert was caused once |
| cache | `services/caching.md` | metrics | a load test with and without it |
| CLI command | `recipes/add-cli-command.md` | `README.md` | exit codes 0, 1 and 2 |
| image, manifest, rollout | `operations/deployment.md` | `templates/` copies in the project | the compose stack, a second release |
| CI, release, changelog | `operations/ci-and-release.md` | workflows | a run of the workflow |
| dependency | `decisions/framework-selection.md`, `recipes/bump-dependency.md` | `go.mod` or `tools/go.mod` | `make vuln`, the diff |
| Go release | `checklists/dependency-upgrade.md` | `go.mod`, `tools/go.mod`, Dockerfile | the gate and the image |
| lint rule | `quality/linting.md` | template and references | a line that breaks the rule |
| test strategy | `quality/testing.md` | the CI jobs | the test fails without the change |
| removal of a contract | `recipes/deprecate-and-remove-contract.md`, `foundations/contracts-and-compatibility.md` | `CHANGELOG.md` | the measured use is zero |
| library release | `recipes/release-library-version.md` | `CHANGELOG.md` | the proxy has the version |
| layout, module, tools | `foundations/project-setup.md` | `Makefile`, `project.mk` | the gate in a new clone |
| decision that is hard to reverse | `../platform/process/decision-records.md` | `decisions/` of the project | the record names a rejected option |
| branch, commit, pull request | `../platform/process/git-workflow.md`, `foundations/style-and-review.md` | `CHANGELOG.md` | `checklists/pr-review.md` |
| second service | `../platform/suite.md` | `contracts/`, `deploy/` | one command starts the suite |

## Verification

| When | Command |
|---|---|
| while you work | `go test ./internal/<package>/` |
| before each commit | `make verify` |
| for SQL | `TEST_DATABASE_URL=... make integration` |
| for a contract | `make api-breaking BASE=origin/main` |
| for the image or the start | `docker compose up --build --wait` |

`make verify` is the gate. It needs no database. Report each command with its result. If a check fails, fix it or say so. Never remove a check, add a `//nolint` or skip a test to pass it.

## Working Rules

- Make the smallest change that solves the task. Keep the shape of the project.
- Read the documentation of the version in `go.mod` before you use an API that you are not sure about.
- Do not leave example code, dead code or an unfilled placeholder.
- For the reasons behind a rule, read [maintainer-reference.md](maintainer-reference.md).
