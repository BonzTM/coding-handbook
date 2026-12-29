# AGENTS.md - TypeScript Project Contract

The fast-path contract for an agent that works in a TypeScript repository. Read this file first.

## Source Of Truth

- The topic pages add detail to this file. They never weaken it.
- [platform/AGENTS.md](../platform/AGENTS.md) owns every value that crosses a process boundary: HTTP bodies, tokens, events, logs, metrics, ports, configuration names and deadlines. It wins over this handbook.
- [framework-selection.md](decisions/framework-selection.md) owns the stack. An exception that is hard to reverse needs an [ADR](../platform/process/decision-records.md).
- The worked examples are [exampleservice](reference/exampleservice/), [exampleworker](reference/exampleworker/) and [examplefrontend](reference/examplefrontend/).
- [maintainer-reference.md](maintainer-reference.md) explains the architecture and lists common failures.

## Fast Path

1. For new work, resolve [spec-intake.md](../platform/process/spec-intake.md) and choose the shape in [README.md](README.md).
2. Find your row in [Change Routing](#change-routing). Read the pages that it names.
3. Keep an exception that the repository already made. Otherwise use these defaults.
4. Prove the narrow behavior first. Then run `npm run verify`.

## Repo-Wide Invariants

- **One package first**: one root `package.json`; npm workspaces require an ADR.
- **Pinned runtime**: the newest Node.js LTS line in `engines` and the exact release in `.nvmrc`; CI uses the pin and `npm ci`.
- **ESM only**: `type: module`; backend imports and output obey NodeNext. No new CommonJS.
- **Strict types**: TypeScript strict baseline is mandatory; `any`, unchecked assertions, and floating promises are forbidden.
- **Boundary parsing**: Zod parses HTTP, env, database rows, messages, files, and external responses before domain use. Requests are strict. Responses and events ignore unknown members.
- **Secure start**: authentication is on by default, and an unsafe configuration stops the process.
- **Dependency direction**: `api -> core <- db`; core imports neither adapter. Composition owns concrete wiring.
- **Cancellation**: `AbortSignal` reaches every I/O and long-running operation; timeouts, retries, and fan-out are bounded.
- **Shutdown**: drain, stop intake, let accepted work finish, and cancel only when the budget ends.
- **Failures**: typed errors preserve `cause`; expected outcomes may use discriminated results; process-level uncaught failures terminate.
- **Telemetry**: Pino JSON logs; OpenTelemetry traces and metrics over OTLP, started before the application loads.
- **Persistence**: `pg` plus parameterized SQL and parsed rows; schema migration is an explicit deployment step.
- **Frontend**: React function components and hooks; TanStack Query owns server state; the browser calls only its own origin; accessibility is a merge gate.
- **Verification**: format, lint, types, tests, audit, and build run through `npm run verify`.

## Change Routing

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| Node, npm, TypeScript, ESM, or repository layout | `package.json`, `.nvmrc`, tsconfig, [foundations/project-setup.md](foundations/project-setup.md) | lockfile, CI, Dockerfile, onboarding | `npm ci`; typecheck; build |
| Module boundary, import direction, alias, or export surface | [foundations/module-design.md](foundations/module-design.md) | package exports, [import check](templates/check-imports.mjs), ESLint, consumers | lint; build; import smoke test |
| Type strictness, assertion, generic, or augmentation | [foundations/type-system.md](foundations/type-system.md) | tsconfig, lint rules, public types, tests | typecheck and negative type proof |
| Domain types, branded IDs, optionality, or collections | [foundations/data-modeling.md](foundations/data-modeling.md) | serialization, DB mapping, contracts | construction and round-trip tests |
| JSON or other wire serialization | [foundations/serialization.md](foundations/serialization.md) | schemas, DTO mappers, golden fixtures | parse, round-trip, golden, rejection tests |
| OpenAPI, shared schema, or compatibility change | [foundations/contracts-and-compatibility.md](foundations/contracts-and-compatibility.md), [recipes/deprecate-and-remove-contract.md](recipes/deprecate-and-remove-contract.md) | clients, release notes, schema artifacts | compatibility review and contract tests |
| Error taxonomy, mapping, or structured logging | [foundations/errors-and-logging.md](foundations/errors-and-logging.md) | problem details, logger fields, redaction | mapping tests; log-once review |
| Async flow, timeout, cancellation, or concurrency | [foundations/async-and-cancellation.md](foundations/async-and-cancellation.md) | callers, shutdown, telemetry | timeout, abort, drain, and bound tests |
| Configuration key or startup default | [foundations/configuration.md](foundations/configuration.md), [recipes/add-config-key.md](recipes/add-config-key.md) | `.env.example`, deploy config, tests | invalid config fails startup |
| Feature flag | [foundations/configuration.md](foundations/configuration.md) (### Feature Flags) | default, owner, expiry, rollout tests | both branches; removal issue |
| Clock, timezone, timer, or schedule | [foundations/time.md](foundations/time.md) | Clock seam, fake timers, storage/wire mapping | deterministic tests; no sleeps |
| Shared helper or cross-cutting construct | [foundations/shared-constructs.md](foundations/shared-constructs.md) | consumers and composition | ownership statement; no cycles |
| Naming, comments, JSDoc, or review heuristics | [foundations/style-and-review.md](foundations/style-and-review.md) | public docs and review checklist | format, lint, API readability |
| Git, commit, branch, or changelog | [git-workflow.md](../platform/process/git-workflow.md), [operations/ci-and-release.md](operations/ci-and-release.md) | changelog, PR template | convention and release-note review |
| HTTP endpoint or response | `src/api/`, [services/http-services.md](services/http-services.md), [recipes/add-http-endpoint.md](recipes/add-http-endpoint.md) | core use case, schemas, telemetry | `app.inject()` tests; smoke test |
| HTTP hook, plugin, or middleware | [services/http-services.md](services/http-services.md), [recipes/add-http-middleware.md](recipes/add-http-middleware.md) | registration scope/order, auth, tests | encapsulation and negative tests |
| Idempotent HTTP write | [services/http-services.md](services/http-services.md), [recipes/add-idempotent-write.md](recipes/add-idempotent-write.md) | dedupe store, replay contract, metrics | duplicates yield one effect |
| React component | [services/react-applications.md](services/react-applications.md), [recipes/add-react-component.md](recipes/add-react-component.md) | styles, accessibility, component tests | RTL user behavior and a11y review |
| React hook | [services/react-applications.md](services/react-applications.md), [recipes/add-react-hook.md](recipes/add-react-hook.md) | call sites, effect cleanup, tests | hook behavior under rerender/unmount |
| Frontend route | [services/react-applications.md](services/react-applications.md), [recipes/add-frontend-route.md](recipes/add-frontend-route.md) | navigation, auth, errors, lazy boundary | navigation and deep-link tests |
| Frontend server-state query or mutation | [services/frontend-data-and-state.md](services/frontend-data-and-state.md) | query keys, API client, invalidation | loading/error/success/cancel tests |
| Frontend form | [services/react-applications.md](services/react-applications.md), [recipes/add-form.md](recipes/add-form.md) | Zod schema, mutation, accessible errors | keyboard, validation, submit tests |
| Frontend bundle, Vite, assets, or code splitting | [services/react-applications.md](services/react-applications.md), [operations/deployment.md](operations/deployment.md) | browser targets, cache headers, CI | production build and bundle review |
| Database query, transaction, or row mapping | `src/db/`, [services/database.md](services/database.md), [recipes/add-database-feature.md](recipes/add-database-feature.md) | core port, schema, telemetry | real PostgreSQL integration test |
| Database migration | migrations, [services/database.md](services/database.md), [recipes/add-migration.md](recipes/add-migration.md) | deploy order, rollback, compatibility | apply on empty and prior schema |
| External HTTP client | `src/lib/http/`, [recipes/add-external-client.md](recipes/add-external-client.md) | timeout, SSRF controls, schemas, telemetry | local-server timeout/parse tests |
| Background worker or scheduler | [foundations/async-and-cancellation.md](foundations/async-and-cancellation.md), [recipes/add-background-worker.md](recipes/add-background-worker.md), [recipes/add-scheduled-job.md](recipes/add-scheduled-job.md) | composition, readiness, telemetry | abort and drain smoke tests |
| Event producer or consumer | [services/eventing-and-messaging.md](services/eventing-and-messaging.md), [recipes/add-event-publisher.md](recipes/add-event-publisher.md), [recipes/add-event-consumer.md](recipes/add-event-consumer.md) | schemas, outbox/inbox, DLQ, telemetry | replay, idempotency, broker integration |
| Cache, key, TTL, or invalidation | [services/caching.md](services/caching.md) | callers, config, metrics | hit/miss/invalidation/stampede tests |
| Logs, metrics, traces, or health endpoints | [operations/observability.md](operations/observability.md), [recipes/add-metric.md](recipes/add-metric.md) | dashboards, alerts, route hooks | `/livez`, `/readyz`, export smoke test |
| Timeout, retry, breaker, rate limit, or load shedding | [operations/resilience.md](operations/resilience.md) | clients/consumers, telemetry, idempotency | fault and load tests |
| Container, runtime limits, signals, or rollout | [operations/deployment.md](operations/deployment.md), [templates/Dockerfile](templates/Dockerfile) | CI image, probes, config | non-root image and shutdown smoke |
| SLO, alert, runbook, incident, or rollout | [operability.md](../platform/process/operability.md), [rollout-readiness.md](../platform/process/rollout-readiness.md), [incident-response.md](../platform/process/incident-response.md), [templates/runbook.md](templates/runbook.md) | dashboards, ownership, error budget | symptom alert and runbook exercise |
| Security-sensitive boundary | [operations/security.md](operations/security.md), [checklists/security-review.md](checklists/security-review.md) | validation, authz, secrets, release note | negative tests; audit; SSRF/injection review |
| Audit logging | [operations/security.md](operations/security.md) (### Audit) | event schema, sink access, retention | action emits tamper-resistant audit record |
| PII, classification, retention, export, or deletion | [data-handling.md](../platform/process/data-handling.md) | schemas, redaction, jobs, access controls | deletion/retention proof; no telemetry leak |
| Access token, role, tenant, or browser session | [operations/security.md](operations/security.md), [platform/security.md](../platform/security.md) | configuration, audit, deny tests | token, role and tenant tests; unsafe start exits |
| CI, dependency automation, publishing, or release | [operations/ci-and-release.md](operations/ci-and-release.md) | lockfile, changelog, artifacts, rollback | clean checkout `npm run verify` |
| New dependency or framework | [decisions/framework-selection.md](decisions/framework-selection.md), [recipes/bump-dependency.md](recipes/bump-dependency.md) | adapter, lockfile, security review | rationale and dependency diff |
| ESLint, Prettier, or type-check policy | [quality/linting.md](quality/linting.md) | scripts, CI, suppressions | lint, format check, typecheck |
| Test taxonomy, fixtures, mocks, or coverage | [quality/testing.md](quality/testing.md) | changed boundary and CI stage | deterministic relevant suite |
| Architecture decision | [decision-records.md](../platform/process/decision-records.md) | new/superseded ADR and affected docs | accepted record before implementation |
| CLI command or flag | [recipes/add-cli-command.md](recipes/add-cli-command.md) | config, help, exit codes | command tests, `--help`, smoke run |
| Package/library version release | [recipes/release-library-version.md](recipes/release-library-version.md), [checklists/release.md](checklists/release.md) | exports, types, changelog, consumers | pack/install smoke and compatibility |
| New repository scaffold | [checklists/new-project.md](checklists/new-project.md), [templates/README.md](templates/README.md) | placeholders, ownership, CI | gate, integration tests and running container |
| Ownership transfer | [handoff.md](../platform/process/handoff.md) | CODEOWNERS, access, runbooks, decisions | new owner verifies and deploys unaided |

## Module Owners

| Path | Owns |
|---|---|
| `src/main.ts` | the process: configuration, telemetry start, signals, exit code |
| `src/index.ts` | composition and the shutdown order. Neither file holds a business rule. |
| `src/core/` | domain behavior and ports. No Fastify, React, Pino, `pg` or environment. |
| `src/api/` | transport schemas, and the mapping between them and core |
| `src/db/` | SQL, transactions, row schemas and their mapping |
| `src/config/` | the parsed environment, created once |
| `src/telemetry/` | the logger and OpenTelemetry, no domain decision |
| `src/lib/` | other adapters: outbound HTTP, tokens, lifecycle |
| `src/testutil/` | builders and fakes. Production code never imports it. |

## Working Norms

- Keep a change small. Keep the architecture unless the task is to change it.
- Do not skip a layer because the types happen to match.
- Keep functions focused. Separate parsing and decisions from I/O. Pass dependencies in.
- Write the test that proves the behavior before you say that it works.
- Fix a failed check, or report the exact failure. Never call a red gate green.

## Baseline Verification

| Goal | Command | Expectation |
|---|---|---|
| lockfile | `npm ci` | installs from a clean checkout and changes no file |
| format | `npm run format:check` | no difference |
| lint | `npm run lint` | no warning, and the [import check](templates/check-imports.mjs) accepts the graph |
| types | `npm run typecheck` | no diagnostic |
| unit tests | `npm test` | pass offline |
| supply chain | `npm audit --audit-level=high` | no advisory without a recorded exception |
| build | `npm run build` | the production artifact |
| **gate** | `npm run verify` | all of the above except the install |
| integration | `npm run test:integration` | the built process passes against real PostgreSQL; a required CI job |

The npm script is canonical. The [Makefile](templates/Makefile) only forwards to it.
