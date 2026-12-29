# AGENTS.md - Python Contract

Fast path for agents that build or change a Python project. Read this file, then only the documents that your row names.

## Purpose

- This file holds the invariants, the routing table and the proof bar.
- [Platform](../platform/AGENTS.md) owns every value that crosses a process boundary: errors, JSON, tokens, events, logs, metrics, ports and deadlines. It wins over this handbook.
- [The reference service](reference/exampleservice/) is the shape to copy. If prose and the reference differ, tell the maintainer.
- Topic documents add detail. They do not weaken this file.

## Fast Path

1. For a new repository, follow [the new-project checklist](checklists/new-project.md).
2. For a change, find its row in [Change Routing](#change-routing). Read what "Start Here" links. Follow another link only when you need it.
3. Write the test first when it is practical.
4. Run the narrow test, then `make verify`.
5. Report what you ran and what failed.

## Repo-Wide Invariants

- **Python**: services require the newest stable minor. Libraries keep a lower tested floor. See [ADR 0001](decisions/0001-python-versions.md).
- **One distribution** in each repository, under `src/<app>/`, with tests outside it.
- **Dependency direction**: `core` imports no adapter, and adapters do not import each other. Only `main.py` connects them. `make imports` enforces this.
- **Boundary parsing**: Pydantic parses HTTP, settings, messages and responses in the adapter. Core receives plain typed values.
- **Typing**: mypy strict. Each suppression names a code and a reason. A library ships `py.typed`.
- **Authentication** is on for every path except the probes. The use case checks the role and passes the tenant to every query.
- **Async**: every task has an owner, a deadline and a stop. No blocking call runs on the event loop. A failed item never ends a worker.
- **Secrets** never enter the repository, an image, a log or an error.
- **PostgreSQL** over verified TLS, through SQLAlchemy async, `asyncpg` and Alembic. A Job runs migrations, never the application.
- **Idempotent writes**: the claim, the change and the stored response share one transaction.
- **Outbound HTTP** uses `httpx2` with a total timeout, bounded retries and a bounded body.
- **Logs** are JSON from one stdlib configuration, for uvicorn too. An error is logged once.
- **Telemetry** is OpenTelemetry over OTLP. No `/metrics` endpoint.
- **Dependencies**: uv owns the lock. A new package needs a reason. A departure from [the default stack](decisions/framework-selection.md) needs an ADR.

## Working Norms

- Keep a change small. Match the shape of the repository, unless the task is architectural.
- Persistence changes need PostgreSQL. A fake does not prove SQL.
- Background work needs a test that stops it.
- A setting is done when a bad value stops the start and every operator surface names it.
- A dependency is done when you can explain the lock diff.

## Change Routing

"Start Here" is what you read and touch first. "Also Update" is what usually changes with it.

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| New repository | [checklists/new-project.md](checklists/new-project.md), [checklists/spec-intake.md](checklists/spec-intake.md) | baseline ADR, every placeholder | `make verify`, then the running container |
| HTTP endpoint, request or response | [recipes/add-http-endpoint.md](recipes/add-http-endpoint.md), [services/http-services.md](services/http-services.md) | `api/openapi.json`, core use case | `uv run pytest tests/unit/api/http` |
| HTTP middleware, limits, headers | [recipes/add-http-middleware.md](recipes/add-http-middleware.md) | `main.py` order | rejection, probe and order tests |
| `POST` that creates something | [recipes/add-idempotent-write.md](recipes/add-idempotent-write.md) | repository, retention | `make test-integration` |
| Wire shape, serialization | [foundations/serialization.md](foundations/serialization.md) | `dto.py`, consumers, fixtures | exact-key tests, `make openapi` |
| Contract evolution or removal | [foundations/contracts-and-compatibility.md](foundations/contracts-and-compatibility.md), [recipes/deprecate-and-remove-contract.md](recipes/deprecate-and-remove-contract.md) | changelog, clients | CI `contract` job; usage is zero |
| Login, token, role, tenancy | [recipes/add-authentication.md](recipes/add-authentication.md) | deployment settings, audit events | deny tests, 403 and cross-tenant 404 |
| Security-sensitive boundary | [operations/security.md](operations/security.md), [checklists/security-review.md](checklists/security-review.md) | validation, NetworkPolicy | negative tests, `make audit` |
| Personal data, retention, deletion | [operations/data-handling.md](operations/data-handling.md) | data inventory, retention worker | retention and deletion tests |
| Domain rule or use case | [foundations/package-design.md](foundations/package-design.md) | fakes, error mapping | `uv run pytest tests/unit/core` |
| Domain type, identifier, enum, money | [foundations/data-modeling.md](foundations/data-modeling.md) | wire and row mapping | construction and round-trip tests |
| Query, table, transaction | [recipes/add-database-feature.md](recipes/add-database-feature.md), [services/database.md](services/database.md) | index, fake | `make test-integration` |
| Migration | [recipes/add-migration.md](recipes/add-migration.md) | `tables.py`, rollout plan | upgrade, downgrade, upgrade |
| Outbound HTTP client | [recipes/add-external-client.md](recipes/add-external-client.md), [operations/resilience.md](operations/resilience.md) | settings, port, fake | retry, budget and oversized-body tests |
| Event producer | [recipes/add-event-publisher.md](recipes/add-event-publisher.md), [services/eventing-and-messaging.md](services/eventing-and-messaging.md) | outbox, schema | real-broker tests |
| Event consumer | [recipes/add-event-consumer.md](recipes/add-event-consumer.md), [services/eventing-and-messaging.md](services/eventing-and-messaging.md) | inbox, dead letters | real-broker tests |
| Background worker | [recipes/add-background-worker.md](recipes/add-background-worker.md) | lifespan, settings | failed, hung and stopped pass |
| Scheduled job | [recipes/add-scheduled-job.md](recipes/add-scheduled-job.md) | manifest | two runs of one window, one effect |
| Task ownership, cancellation, shutdown | [foundations/concurrency-and-asyncio.md](foundations/concurrency-and-asyncio.md) | budgets in settings | `tests/unit/test_server.py` |
| gRPC method or server | [recipes/add-grpc-method.md](recipes/add-grpc-method.md), [services/grpc-services.md](services/grpc-services.md) | generated modules | clean regeneration, channel tests |
| Server-rendered pages, sessions, CSRF | [services/web-apps.md](services/web-apps.md) | templates, session store | CSRF and XSS tests |
| Cache | [services/caching.md](services/caching.md) | invalidation, metrics | staleness and tenant isolation tests |
| Setting or feature flag | [recipes/add-config-key.md](recipes/add-config-key.md) | `.env.example`, README, manifest | `uv run pytest tests/unit/test_config.py` |
| Error handling or log field | [foundations/errors-and-logging.md](foundations/errors-and-logging.md) | problem table | one record for each failure |
| Metric, trace, probe | [recipes/add-metric.md](recipes/add-metric.md), [operations/observability.md](operations/observability.md) | dashboards, alerts | in-memory reader tests |
| SLO, alert, runbook | [operations/operability.md](operations/operability.md), [templates/runbook.md](templates/runbook.md) | dashboards | a test alert reaches the owner |
| Time, schedule, timeout value | [foundations/time.md](foundations/time.md) | injected clock | no real sleep in the test |
| CLI command | [recipes/add-cli-command.md](recipes/add-cli-command.md) | `[project.scripts]`, README | success, failure and usage exit codes |
| Types, generics, stubs | [foundations/typing-discipline.md](foundations/typing-discipline.md) | callers | `make types` |
| Lint, format, type or import policy | [quality/linting.md](quality/linting.md) | `pyproject.toml`, template | the whole gate |
| Tests, fakes, coverage | [quality/testing.md](quality/testing.md) | fixtures | `make test` |
| Names, docstrings, function shape | [foundations/style-and-review.md](foundations/style-and-review.md) | callers | review |
| Shared module or construct | [foundations/shared-constructs.md](foundations/shared-constructs.md) | `main.py` | `make imports` |
| Package, tool, interpreter or image version | [recipes/bump-dependency.md](recipes/bump-dependency.md) | lock, `Dockerfile` | gate and integration suite |
| New package or framework | [decisions/framework-selection.md](decisions/framework-selection.md) | ADR when it departs | reason, lock diff, `make audit` |
| Repository layout, packaging | [foundations/project-setup.md](foundations/project-setup.md) | `Makefile`, `Dockerfile` | `uv build` |
| CI, release workflow | [operations/ci-and-release.md](operations/ci-and-release.md) | [workflow templates](templates/README.md) | the workflow run |
| Library release | [recipes/release-library-version.md](recipes/release-library-version.md) | changelog, version | install the published artifact |
| Image, Kubernetes, rollout | [operations/deployment.md](operations/deployment.md) | manifests, budgets | `docker compose up --build --wait` |
| Branch, commit, pull request | [foundations/git-workflow.md](foundations/git-workflow.md) | changelog | [checklists/pr-review.md](checklists/pr-review.md) |
| Decision that is hard to reverse | [decisions/architecture-decision-records.md](decisions/architecture-decision-records.md) | superseded record | status, alternatives, consequences |
| Second service in the product | [../platform/suite.md](../platform/suite.md) | contracts, root compose file | the suite starts with one command |

## Verification

```bash
uv run pytest tests/unit/<area>   # narrow proof first
make verify                       # the gate, the same as CI
make test-integration             # SQL, migrations, transactions
docker compose up --build --wait  # image, migration, probes
```

`make verify` runs lock-check, sync, format-check, lint, imports, types, test and audit. If it fails, fix the cause or report it. Do not relax the gate.

## More

- Why the rules exist: [maintainer-reference.md](maintainer-reference.md)
- All procedures: [recipes/README.md](recipes/README.md), [checklists/README.md](checklists/README.md)
- For people who run a team: [onboarding-and-handoff.md](onboarding-and-handoff.md), [checklists/incident-response.md](checklists/incident-response.md), [glossary.md](glossary.md). You do not need them to build.
- To change this handbook: [CONTRIBUTING.md](CONTRIBUTING.md)
