# Framework Selection

The default stack, and what a departure from it needs.

## Default Approach

Start with the standard library and the locked stack. Add a package only when it clearly improves correctness, interoperability or operation. Prefer a package that stays in one adapter to a framework that becomes the architecture.

### Approval Questions

Answer these in the pull request, or in the ADR:

1. Which problem do the standard library and the locked stack not solve well enough?
2. What does the package cost in maintenance, upgrades, types, license, transitive packages and security?
3. Does it add hidden discovery, global state, implicit I/O, metaprogramming or limits on the event loop?
4. Is it maintained, typed enough for strict mypy, covered by advisories, and replaceable behind a boundary?

## Default Choices By Concern

| Concern | Default | Acceptable escalation | Avoid by default |
|---|---|---|---|
| runtime | [ADR 0001](0001-python-versions.md): the newest stable minor for a service, a lower tested floor for a library | another floor through an ADR | a floor that no job tests; the free-threaded build without proof for each compiled package |
| project metadata and layout | PEP 621 `pyproject.toml`; one distribution, one import package under `src/`; see [project setup](../foundations/project-setup.md) | several distributions through an ADR, when they have independent releases | `setup.py`; a flat layout |
| environment and lock workflow | uv with a committed `uv.lock` | pip-tools where an organization requires it, with a reviewed lock and the same gate | Poetry in a new repository; a mix of tools; `pip install` in CI |
| build backend | [`uv_build`](https://docs.astral.sh/uv/concepts/build-backend/) | Hatchling for a build hook or an unusual layout; a special backend for a native extension | implicit setuptools |
| console entry points | `[project.scripts]` and `__main__.py`, which call one thin function | none | rules in `__main__.py` |
| ASGI framework | FastAPI with thin routes | Starlette for a lower-level surface; Litestar when mandated or measured | Django for a service; framework types in `core` |
| ASGI server | uvicorn, started by `server.py`; see [ADR 0003](0003-one-process-standard-loop.md) | `httptools` and `uvloop` after a measurement | `--reload` in production; `--workers`; `limit_concurrency` |
| lifespan / resources | `create_app()` builds resources without I/O; the lifespan runs workers and closes resources | a separate lifecycle object for a process without HTTP | a client or engine for each request; startup events |
| validation | Pydantic v2 at boundaries, mapped to core values | plain parsing in a small library or CLI | a Pydantic model as a domain entity |
| configuration | pydantic-settings from the process environment, loaded once ([docs](https://docs.pydantic.dev/latest/concepts/pydantic_settings/)) | mounted secret files | `os.getenv` elsewhere; a `.env` file that the code reads |
| typing | mypy strict; see [linting](../quality/linting.md) | another checker through an ADR | broad `Any`; unscoped ignores |
| boundary enforcement | [Import Linter](https://import-linter.readthedocs.io/en/stable/), Ruff `TID` for relative imports | an architecture test for a rule that Import Linter cannot express | folder names and review alone |
| lint and format | Ruff; [linting](../quality/linting.md) lists the families | a preview rule after a review | a second formatter; all rules at once |
| outbound HTTP | [ADR 0002](0002-httpx2.md): one `httpx2.AsyncClient` for each dependency, with timeouts, a connection limit and bounded reads | a synchronous client in a synchronous CLI | `httpx`; `requests` in a service; a client for each call |
| token validation | `PyJWT[crypto]` with an asynchronous key cache; see [add authentication](../recipes/add-authentication.md) | the provider's middleware through an ADR | hand-written JWT parsing; `PyJWKClient` in asynchronous code; a static shared token |
| retries / backoff | the small loop in `clients/catalog.py`; see [resilience](../operations/resilience.md#retries) | Tenacity through an ADR, when policies must be combined | a retry decorator that hides its policy |
| circuit breaker | none; see [resilience](../operations/resilience.md#degradation) | a breaker through an ADR, after a measured failure | a breaker on every client |
| persistence | `sqlalchemy[asyncio]` with `asyncpg`; typed `Mapped[]` tables behind repositories; see [database](../services/database.md) | SQLAlchemy Core for a SQL-first module; psycopg through an ADR | ORM rows in core; interpolated SQL; `expire_on_commit=True` |
| schema migrations | Alembic, run by a Job | another artifact that the platform requires | a migration at start; SQL that somebody runs by hand |
| transactions | `transaction()` in the repository method | a SQLAlchemy Core transaction | an ambient session; a commit in a helper; a network call inside |
| caching | none until measured; see [caching](../services/caching.md) | Redis or Valkey through an ADR | an unbounded dictionary |
| messaging | a client for [the broker of the suite](../../platform/events.md#broker), chosen in an ADR, behind ports in `core` | a managed bus | broker types in core; a framework that hides settlement |
| job scheduling | the polling worker for an interval; a Kubernetes CronJob for a calendar time | APScheduler through an ADR | an unowned task; one replica assumed |
| CLI | `argparse` | Typer or Click through an ADR, for many nested commands and completion | a framework for a few flags |
| logging | stdlib `logging` with one JSON formatter; see [errors and logging](../foundations/errors-and-logging.md) | structlog through an ADR | `basicConfig`; a text mode; two logging stacks |
| metrics | OpenTelemetry metrics over OTLP | Prometheus scraping for the whole suite, through a platform ADR | `prometheus-client` in one service; identifiers as attributes |
| tracing | OpenTelemetry; FastAPI's own spans, `HTTPX2ClientInstrumentor`, `SQLAlchemyInstrumentor` | a manual span for an owned phase | `opentelemetry-instrumentation-fastapi`; a vendor SDK; payloads in spans |
| health | `/livez` local, `/readyz` with bounded cached checks | none | a dependency call in `/livez` |
| server-rendered templates | Jinja2 with autoescape; see [web apps](../services/web-apps.md) | a frontend architecture through an ADR | HTML from strings; a single-page application by habit |
| sessions | a random identifier in a cookie, state in PostgreSQL | a session package through an ADR, after a review of fixation and revocation | a JWT as a session; private state in a signed cookie |
| CSRF | a token in the session, plus `Origin` and `Sec-Fetch-Site` checks | reviewed middleware in the HTTP adapter | `SameSite` alone; a global exemption |
| gRPC | `grpcio` with `grpcio-tools`, `mypy-protobuf` and the stub packages; see [gRPC services](../services/grpc-services.md) | Buf when the organization already runs it | hand-written stubs; unreviewed generated code |
| testing | pytest, pytest-asyncio in strict mode, `testcontainers` for PostgreSQL | Hypothesis through an ADR for parsers and state machines | `unittest.TestCase`; sleeps; SQLite as proof |
| test doubles | fakes for the ports | `unittest.mock` with autospec for one failure that a fake cannot express | patches deep in the implementation; tests of the call order |
| time | aware UTC, a monotonic clock for durations, an injected clock | `zoneinfo` for calendar rules | a naive `datetime`; `now()` in a decision |
| serialization | Pydantic JSON; protobuf for gRPC | the standard `json` module for small internal data | `pickle` across a boundary; two serializers for one contract |
| XML / YAML | `defusedxml`; `yaml.safe_load` | no parser when the format is unnecessary | the standard XML parsers for untrusted data; `yaml.load` |
| subprocesses | `subprocess.run` or `asyncio.create_subprocess_exec` with an argument list, a timeout and a checked exit | a reviewed shell call of a fixed script | `shell=True` with data; unbounded output |
| secrets manager | environment variables from the secret store of the platform | a Vault or cloud client in `clients/`, when a value must change at run time | a secret in source, the lock, an image or a log |
| audit sink | the `audit` logger; the platform routes it by its `stream` field | an append-only store when a regulation needs it | audit records that `LOG_LEVEL` controls |
| supply chain | `uv.lock`; `pip-audit` on the exported lock; update pull requests; SBOM, provenance and scan in the release workflow | `uv audit` when it leaves preview | floating installs; an action pinned by tag |
| build entry point | `make verify`; see [CI and release](../operations/ci-and-release.md#the-gate) | more stages for generated code | a gate that rewrites files |

## Mandated Frameworks

If the owner or the platform requires another framework, for example Django, Celery or Poetry, use it and keep the rest.

- Record an ADR with the requirement, the default that it replaces, the packages that may import it, the effect on the lock and the process, and the condition for a new decision. Answer the approval questions too.
- Keep its types in their adapter. `core` keeps plain values and its own ports.
- Name each procedure of this handbook that changes, and the replacement for its proof. Django, for example, needs its own start, shutdown, validation, migration and test proof. Poetry replaces the uv commands, not the lock or the audit.
- Everything else stays: the Python floor, `src/`, the direction of imports, types, owned tasks, validation at the boundary, one log record for an error, integration tests and `make verify`.

## Common Mistakes And Forbidden Patterns

- A package because it is familiar, new, or saves a few lines.
- A package in the column "Avoid by default", or an escalation without its ADR.
- `requests`, a synchronous engine or a blocking call in an asynchronous service.
- A package without a review of its types.

## Verification And Proof

```bash
make verify
git diff pyproject.toml uv.lock
```

- The approval questions have answers, and you can explain every direct and transitive package.
- Generated code, wheel contents, migrations, start and shutdown have their own proof when the package affects them.
- An ADR for a departure names the package, the failure of the default, the packages that may import it, the costs, the migration, the rollback, the proof and the condition for removal. See [architecture decision records](../../platform/process/decision-records.md).
