# Python Handbook

The default engineering contract for new Python services, workers, CLIs and libraries. It is not a language tutorial.

## Start Here

- **Agents:** read [AGENTS.md](AGENTS.md).
- **People:** read this page, then run [the reference service](reference/exampleservice/README.md#run-it).
- **New project:** follow [the new-project checklist](checklists/new-project.md).

Values that must match other languages are in [platform](../platform/README.md).

## Default Stack

| Concern | Default |
|---|---|
| Python | the newest stable minor for services, a lower floor for libraries ([ADR 0001](decisions/0001-python-versions.md)) |
| Environment, lock, build | uv, `uv.lock`, `uv_build` |
| HTTP | FastAPI on uvicorn |
| Boundary parsing and settings | Pydantic, pydantic-settings |
| Authentication | OpenID Connect access tokens, checked with PyJWT |
| Data | PostgreSQL, SQLAlchemy async, `asyncpg`, Alembic |
| Outbound HTTP | httpx2 ([ADR 0002](decisions/0002-httpx2.md)) |
| Logs | stdlib `logging`, one JSON format |
| Metrics and traces | OpenTelemetry over OTLP |
| Tests | pytest, hand-written fakes, PostgreSQL in Docker |
| Policy | Ruff, mypy strict, Import Linter, pip-audit |

[Framework selection](decisions/framework-selection.md) has the full table and the rules for a departure.

## Reading Paths

Everyone reads [project setup](foundations/project-setup.md), [package design](foundations/package-design.md) and [testing](quality/testing.md) first.

| You build | Then read |
|---|---|
| HTTP service | [HTTP services](services/http-services.md), [add authentication](recipes/add-authentication.md), [database](services/database.md), [security](operations/security.md), [observability](operations/observability.md), [resilience](operations/resilience.md), [deployment](operations/deployment.md) |
| Server-rendered web application | the HTTP path, then [web apps](services/web-apps.md) |
| Worker | [concurrency and asyncio](foundations/concurrency-and-asyncio.md), [add background worker](recipes/add-background-worker.md), [database](services/database.md), [security](operations/security.md), [observability](operations/observability.md), [deployment](operations/deployment.md) |
| Event-driven service | the HTTP or worker path, then [eventing and messaging](services/eventing-and-messaging.md) |
| gRPC service | the HTTP path, then [gRPC services](services/grpc-services.md) |
| CLI | [add CLI command](recipes/add-cli-command.md), [configuration](foundations/configuration.md) |
| Library | [typing discipline](foundations/typing-discipline.md), [contracts and compatibility](foundations/contracts-and-compatibility.md), [release library version](recipes/release-library-version.md) |

## What Is Proven

| Topic | Evidence |
|---|---|
| HTTP, authentication, tenancy, idempotency, PostgreSQL, migrations, outbound calls, a polling worker, telemetry, shutdown | code and tests in the reference service |
| gRPC layout and generation | a trial, described in [gRPC services](services/grpc-services.md) |
| broker, outbox, inbox, dead letters, sessions, CSRF, caching | prose only |

## What This Handbook Optimizes For

- code that is still obvious after six months
- boundaries that make tests and changes cheap
- behavior that is safe under load and easy to diagnose
- defaults that stop an agent from inventing an architecture for each task
- few dependencies, each with a reason

## Map

- `foundations/` - setup, package design, settings, errors, asyncio, types, time, data, contracts
- `services/` - HTTP, gRPC, web pages, events, database, cache
- `operations/` - observability, security, resilience, deployment, CI and release
- [platform process pages](../platform/README.md) - spec intake, data handling, git, ADRs, objectives and alerts, rollout, incidents, handoff
- `quality/` - tests, lint and type policy
- `decisions/` ([index](decisions/README.md)) - default stack and handbook ADRs
- `recipes/` ([index](recipes/README.md)) and `checklists/` ([index](checklists/README.md)) - procedures and review gates
- `templates/` ([index](templates/README.md)) - files that a project copies
- `reference/` - [exampleservice](reference/exampleservice/)
- [glossary.md](glossary.md), [handoff.md](../platform/process/handoff.md), [CONTRIBUTING.md](CONTRIBUTING.md)
