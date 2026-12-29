# Framework Selection

Rules for deciding when a dependency earns its complexity cost.

## Default Approach

Start with the standard library and the locked stack. Add third-party packages only when they clearly improve correctness, interoperability, or operator experience. Prefer dependencies confined to adapters over frameworks that become the application architecture.

### Approval Questions

Before adding a dependency, answer all of these:

1. What concrete problem does the stdlib or locked stack fail to solve well enough?
2. What maintenance, upgrade, typing, licensing, supply-chain, and security cost does this add?
3. Does it introduce runtime discovery, hidden global state, implicit I/O, metaprogramming, event-loop constraints, or framework lock-in?
4. Is it actively maintained, license-compatible, typed enough for strict mypy, auditable, and replaceable behind an existing boundary?

## Default Choices By Concern

| Concern | Default | Acceptable escalation | Avoid by default |
|---|---|---|---|
| runtime | [ADR 0001](0001-python-versions.md): the newest stable minor for a service, a lower tested floor for a library | another floor through an ADR | a floor that no job tests; the free-threaded build without proof for each compiled package |
| project metadata and layout | PEP 621 `pyproject.toml`; one distribution and one import package under `src/<app>/`; `tests/` outside `src/` | multiple distributions/workspaces via ADR when independently released packages require them | `setup.py` as primary metadata; flat layouts whose tests import from the checkout accidentally |
| environment and lock workflow | uv; applications commit `uv.lock`; local and CI run the same Make targets | pip-tools for an established organizational workflow that preserves a reviewed lock and identical gate | Poetry for new repos; mixing uv, pip, and Poetry state; ad hoc `pip install` in CI |
| build backend | `uv_build` for pure-Python packages; it validates the single-module structure and integrates with uv ([official guidance](https://docs.astral.sh/uv/concepts/build-backend/)) | Hatchling for build hooks, unusual layouts, or features `uv_build` cannot express; specialized backend for native extensions | legacy implicit setuptools behavior; backend choice hidden from `pyproject.toml` |
| console entry points | `[project.scripts]` calling a thin synchronous function; `__main__.py` delegates | a dedicated runner wrapper for an asyncio process | executable source files as the only interface; business logic in `__main__.py` |
| ASGI framework | FastAPI with thin routers and dependency wiring; Pydantic DTOs mapped into core ([dependencies](https://fastapi.tiangolo.com/tutorial/dependencies/)) | Starlette for a deliberately lower-level ASGI surface; Litestar when mandated or justified by a measured requirement | Django for service sidecars; framework models, requests, or dependency containers in core |
| ASGI server | uvicorn, started by `server.py` | `httptools` and `uvloop` after a measurement | `--reload` in production; `--workers`; `limit_concurrency` |
| lifespan / resources | `create_app()` builds resources without I/O; the lifespan runs workers and closes resources | a separate lifecycle object for a process without HTTP | a client or engine for each request; startup events |
| validation | Pydantic v2 at trust boundaries only; explicit DTO-to-domain mapping | stdlib parsing for a small library/CLI boundary | Pydantic models as domain entities; passing raw dictionaries through layers |
| configuration | pydantic-settings from the process environment, loaded once ([docs](https://docs.pydantic.dev/latest/concepts/pydantic_settings/)) | mounted secret files | `os.getenv` elsewhere; a `.env` file that the code reads |
| typing | mypy strict; see [linting](../quality/linting.md) | another checker through an ADR | broad `Any`; unscoped ignores |
| boundary enforcement | [Import Linter](https://import-linter.readthedocs.io/en/stable/) forbidden/layer contracts, run by `uv run lint-imports`; Ruff `TID` for import hygiene | a repo-specific architecture test only when Import Linter cannot express a real boundary | relying on folder names and review comments alone; circular adapter imports |
| lint and format | Ruff for both; curated stable families `E`, `W`, `F`, `I`, `UP`, `B`, `SIM`, `C4`, `DTZ`, `T20`, `PT`, `RET`, `RUF`, `ASYNC`, `S`, `PL`, `TRY`, `N`, `A`, `ISC`, `PIE`, `PERF`, `FURB`, `TID` ([rule catalog](https://docs.astral.sh/ruff/rules/)) | narrow per-file ignores with written reason; preview rules only after deliberate review | blanket `noqa`; formatter overlap; selecting all PL/TRY/S rules without curating conflicts and test exceptions |
| outbound HTTP | [ADR 0002](0002-httpx2.md): one `httpx2.AsyncClient` for each dependency, with timeouts, a connection limit and bounded reads | a synchronous client in a synchronous CLI | `httpx`; `requests` in a service; a client for each call |
| token validation | `PyJWT[crypto]` with an asynchronous key cache; see [add authentication](../recipes/add-authentication.md) | the provider's middleware through an ADR | hand-written JWT parsing; `PyJWKClient` in asynchronous code; a static shared token |
| retries / backoff | small hand-rolled bounded retry loop with exponential backoff, full jitter, explicit retryable outcomes, injected sleep/random seams | Tenacity via ADR when policy composition genuinely outgrows the readable loop | unbounded retries, zero jitter, retrying non-idempotent effects, hidden decorator policy |
| circuit breaker | none; deadlines, concurrency limits, bounded retries, and load shedding first | a breaker via ADR when measured dependency failure demands it and state transitions are observable | a breaker on every client; process-local state treated as globally authoritative |
| persistence | `sqlalchemy[asyncio]` with `asyncpg`; typed `Mapped[]` tables behind repositories; see [database](../services/database.md) | SQLAlchemy Core for a SQL-first module; psycopg through an ADR | ORM rows in core; interpolated SQL; `expire_on_commit=True` |
| schema migrations | Alembic revisions, explicit deploy/init step, expand/contract for destructive changes | separate migration artifact or job required by the platform | auto-migrate on normal startup; hand-applied SQL without version history |
| transactions | repository/unit-of-work boundary owns one explicit async session scope | SQLAlchemy connection/Core transaction for SQL-heavy paths | ambient sessions; commits hidden inside unrelated helpers; network calls inside open DB transactions |
| caching | no cache until measured; then bounded TTL data with explicit keys, invalidation, and stampede control | redis-py/Valkey for cross-instance sharing or working sets that do not fit a process, via ADR | unbounded dictionaries; caching ORM/Pydantic objects; correctness depending on TTL alone |
| messaging | a client for [the broker of the suite](../../platform/events.md#broker), chosen in an ADR, behind ports in `core` | a managed bus | broker types in core; a framework that hides settlement |
| job scheduling | the polling worker for an interval; a Kubernetes CronJob for a calendar time | APScheduler through an ADR | an unowned task; one replica assumed |
| CLI | stdlib `argparse` | Typer or Click via ADR for substantial nested commands, completion, and shared CLI UX | framework dependency for a few flags; parsing scattered through business logic |
| logging | stdlib `logging` with one JSON formatter; see [errors and logging](../foundations/errors-and-logging.md) | structlog through an ADR | `basicConfig`; a text mode; two logging stacks |
| metrics | OpenTelemetry metrics over OTLP | Prometheus scraping for the whole suite, through a platform ADR | `prometheus-client` in one service; identifiers as attributes |
| tracing | OpenTelemetry; FastAPI's own spans, `HTTPX2ClientInstrumentor`, `SQLAlchemyInstrumentor` | a manual span for an owned phase | `opentelemetry-instrumentation-fastapi`; a vendor SDK; payloads in spans |
| health | `/livez` local, `/readyz` with bounded cached checks | none | a dependency call in `/livez` |
| server-rendered templates | Jinja2 with autoescape, templates loaded once, explicit view models | a frontend architecture through ADR when interaction genuinely outgrows server rendering | string-built HTML; marking untrusted content safe; SPA by reflex for form-over-data |
| sessions | opaque high-entropy session ID in Secure, HttpOnly, SameSite cookie; server-side state in an existing store with rotation/expiry ([OWASP session guidance](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html)) | framework/session package via ADR after cookie, fixation, revocation, and storage semantics are reviewed | JWT cookie as a session substitute; sensitive state in client-readable signed cookies; hand-rolled cryptography |
| CSRF | synchronizer token tied to the server-side session on every state-changing browser request; Origin/Sec-Fetch validation as defense in depth ([OWASP CSRF guidance](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html)) | vetted middleware integrated at the HTTP adapter | state changes over GET; disabling CSRF globally; SameSite alone treated as complete protection |
| gRPC | `grpcio` with `grpcio-tools`, `mypy-protobuf` and the stub packages; see [gRPC services](../services/grpc-services.md) | Buf when the organization already runs it | hand-written stubs; unreviewed generated code |
| testing | pytest, pytest-asyncio in strict mode, `testcontainers` for PostgreSQL | Hypothesis through an ADR for parsers and state machines | `unittest.TestCase`; sleeps; SQLite as proof |
| test doubles | hand-rolled fakes at consumer-owned `Protocol` seams | `unittest.mock` when a focused fake is disproportionately expensive | patching deep implementation paths; autospec-free dynamic mocks; call-order tests that pin internals |
| time | aware UTC `datetime` at boundaries, monotonic clocks for elapsed time, injected clock/sleep for logic | IANA zone handling when the domain requires civil-time rules | naive datetimes crossing boundaries; `datetime.now()` embedded in business decisions |
| serialization | Pydantic v2 JSON at HTTP/message boundaries; protobuf for gRPC; explicit unknown-field and compatibility policy | stdlib `json` for small internal library surfaces | `pickle` across trust boundaries; multiple serializers for the same contract; implicit ORM serialization |
| XML / YAML | `defusedxml` for untrusted XML; `yaml.safe_load` when YAML is required ([OWASP XML guidance](https://cheatsheetseries.owasp.org/cheatsheets/XML_External_Entity_Prevention_Cheat_Sheet.html)) | no parser when the format is unnecessary | stdlib XML parsers on hostile data; `yaml.load` on untrusted input |
| subprocesses | `subprocess.run` with argv list, timeout, checked return; `asyncio.create_subprocess_exec` in async paths | explicitly reviewed shell invocation for a fixed trusted script only | `shell=True` with dynamic data; ignored exit codes; unbounded output |
| secrets manager | env vars or mounted files injected by the platform; settings stores secret values in non-revealing types where practical | org-provided Vault/cloud manager behind `clients/` when runtime fetch is required | secrets in source, `uv.lock`, images, build args, logs, errors, repr, or telemetry |
| audit sink | the `audit` logger; the platform routes it by its `stream` field | an append-only store when a regulation needs it | audit records that `LOG_LEVEL` controls |
| supply chain | `uv.lock`; `pip-audit` on the exported lock; update pull requests; SBOM, provenance and scan in the release workflow | `uv audit` when it leaves preview | floating installs; an action pinned by tag |
| build entry point | `make verify`; see [CI and release](../operations/ci-and-release.md#the-gate) | more stages for generated code | a gate that rewrites files |

## Mandated Frameworks

Sometimes the requester or platform mandates Django, Litestar, Poetry, structlog, Celery, a broker framework, or another stack this table would not choose. Honor the mandate without silently broadening it:

- Record an ADR stating that the requester mandated it, the concrete requirement, allowed package areas, default displaced, lock/runtime consequences, and re-evaluation trigger. The Approval Questions still get written answers; “mandated” answers the first.
- Preserve framework-independent invariants: the Python floor, `src/`+`tests/`, PEP 621 metadata, core dependency direction, typed boundaries, owned tasks and cancellation, boundary validation, log-once behavior, real integration proof, and full `make verify`.
- Confine framework types to the relevant adapter. HTTP framework types stay in `api/http`; ORM/broker/client types stay in their adapters. Core consumes plain values and core-owned `Protocol`s.
- State which handbook procedures change. Mandated Django replaces FastAPI router/lifespan mechanics and must name equivalent startup, shutdown, validation, migration, and testing proof. Mandated Poetry replaces uv workflow commands only where the mandate explicitly requires it; it does not relax locking, PEP 621 interoperability, or audit proof.
- A mandate covers only the named framework. It is not permission to weaken unrelated defaults.

## Common Mistakes And Forbidden Patterns

- No dependency added because it is familiar, fashionable, or avoids a small amount of explicit code.
- No application with an uncommitted or knowingly stale `uv.lock`; no CI install that silently resolves a different graph.
- No FastAPI, Pydantic DTO, SQLAlchemy model, httpx2 response, protobuf message, broker record, or telemetry SDK type in core.
- No `requests`, blocking file/process calls, or synchronous SQLAlchemy engine on an async service path.
- No unowned task, swallowed `CancelledError`, unbounded gather/fan-out, infinite retry, or external operation without a deadline.
- No auto-migration on normal startup, dynamic SQL interpolation, `shell=True` with external data, unsafe YAML/XML loading, or `pickle` at a trust boundary.
- No structlog, Tenacity, Typer/Click, Hypothesis, distributed cache, scheduler, messaging framework, or alternate ASGI framework without its stated escalation proof and ADR.
- No blanket Ruff/mypy suppression, broad `Any` escape hatch, or package lacking typing review.
- No bare error strings, secret-bearing exceptions/reprs, high-cardinality metric labels, or duplicate logs at multiple layers.
- No exception to this table without an ADR.

## Verification And Proof

A dependency choice is proven before merge:

- Approval Questions are answered in the PR or ADR.
- `pyproject.toml` and `uv.lock` diffs account for every direct and transitive addition; license, typing, maintenance, runtime, and build impact are understood.
- `make verify` passes.
- Generated code, wheel/sdist contents, migration behavior, startup/shutdown, or real external boundary proof is added when the dependency affects those surfaces.
- Any departure from the table has an ADR cross-linking [architecture-decision-records.md](architecture-decision-records.md).

### Decision Record

An exception ADR records the package and why the default failed, permitted package areas, operational/security/license/typing tradeoffs, migration and rollback, proof, and removal trigger.
