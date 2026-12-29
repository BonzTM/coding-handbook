# Glossary

Terms of this handbook. Look up one entry when you need it. You do not need to read this page to build.

| Term | Meaning | Owner |
|---|---|---|
| Adapter | A module under `api/`, `db/`, `clients/`, `workers/` or `telemetry/` that translates one technology to a port or a core value. It has no business rules. | [package design](foundations/package-design.md) |
| ADR | A short record of one decision, its alternatives and its consequences. A new record supersedes it. Nobody rewrites it. | [ADRs](../platform/process/decision-records.md) |
| ASGI | The interface between uvicorn and FastAPI. Its types stop at `api/http/`. | [HTTP services](services/http-services.md) |
| Composition root | `main.py`. It builds and connects every resource and owns no business rule. | [project setup](foundations/project-setup.md) |
| Contract | A shape or behavior that another component depends on. | [contracts and compatibility](foundations/contracts-and-compatibility.md) |
| Core | `src/<app>/core/`: domain types, use cases and ports, without a framework. | [package design](foundations/package-design.md) |
| Distribution package | What `[project].name` names and a wheel contains. Its name can have hyphens and can differ from the import package. | [project setup](foundations/project-setup.md) |
| Drain delay | The time in which `/readyz` returns 503 and the listener still accepts, so that traffic can move away. uvicorn calls it a lame duck period. | [platform operations](../platform/operations.md#deadlines) |
| Exception group | What a task group raises when children fail. `except*` handles a part of it. | [concurrency and asyncio](foundations/concurrency-and-asyncio.md) |
| Fail-fast settings | One settings object that is complete before a listener, worker or client starts. An invalid value stops the process. | [configuration](foundations/configuration.md) |
| Idempotency | A repeated request or message has no second effect. The record of the first one commits with its effect. | [platform HTTP](../platform/http-contract.md#idempotent-writes) |
| Import package | What code imports, for example `orders` in `src/orders/`. | [project setup](foundations/project-setup.md) |
| Inbox | The table of processed event identifiers. Its row commits with the change. | [eventing](services/eventing-and-messaging.md) |
| Lifespan | The FastAPI context manager that runs workers while the service serves, and closes resources after requests finish. | [HTTP services](services/http-services.md) |
| Liveness | `/livez`: the process can do its job. If not, the platform restarts it. | [observability](operations/observability.md) |
| Lockfile | `uv.lock`: the exact packages of an environment. | [project setup](foundations/project-setup.md) |
| Outage | A dependency of every message or pass is unreachable. It is not a failed attempt. | [platform events](../platform/events.md#retry-and-dead-letters) |
| Outbox | The table of events to publish. Its row commits with the change. | [eventing](services/eventing-and-messaging.md) |
| Port | A small `Protocol` in `core` that says what a use case needs. | [package design](foundations/package-design.md#ports) |
| `py.typed` | The marker file that makes the types of a library visible to its users. | [typing discipline](foundations/typing-discipline.md) |
| Readiness | `/readyz`: the process should get traffic now. A process can be live and not ready. | [observability](operations/observability.md) |
| Relay | The worker that publishes outbox rows. | [eventing](services/eventing-and-messaging.md) |
| Sdist, wheel | The source archive, and the installable archive that is built from it. | [CI and release](operations/ci-and-release.md) |
| Settlement | The acknowledgement, retry or dead letter of a message, after the effect is durable. | [eventing](services/eventing-and-messaging.md) |
| SLI, SLO | A ratio of good events that users notice, and its target over a time window. | [operability](../platform/process/operability.md) |
| `src/` layout | The import package is below `src/`, so tests use the installed package. | [project setup](foundations/project-setup.md) |
| Structured concurrency | Child tasks end before the block that started them ends. | [concurrency and asyncio](foundations/concurrency-and-asyncio.md) |
| Trust boundary | A place where data enters: HTTP, settings, files, queues, rows, caches or other services. | [security](operations/security.md) |
| Verify gate | `make verify`. A developer and CI run the same target. | [CI and release](operations/ci-and-release.md#the-gate) |
| Wire model | A Pydantic or generated type at a boundary. An adapter maps it to a core value. Also called a DTO. | [serialization](foundations/serialization.md) |
