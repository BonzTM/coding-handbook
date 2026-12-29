# Maintainer Reference

Why the Python architecture has this shape, and where to look when it goes wrong. Read [AGENTS.md](AGENTS.md) first.

## Architecture

```text
__main__.py ──> main.py ──> every adapter ──> core
                  │
                  └── owns: engine, HTTP clients, telemetry, worker, lifetime
```

| Package | Owns | Never contains |
|---|---|---|
| `core/` | values, use cases, authorization, ports, audit events | FastAPI, Pydantic, SQLAlchemy, httpx2, OpenTelemetry |
| `api/http/` | envelope middleware, problems, routes, wire models | queries, outbound calls |
| `api/grpc/` | servicers, status mapping, interceptors | the same |
| `db/` | engine, transaction, tables, repositories, idempotency | wire models |
| `clients/` | outbound calls, token validation | database access |
| `workers/` | the loop and broker settlement | domain rules |
| `telemetry/` | log format, audit sink, readiness, providers | decisions |
| `config.py`, `context.py`, `lifecycle.py`, `server.py` | process-wide values | domain rules |

Adapters do not import each other. When one needs another, `main.py` passes a function. For example, readiness receives `ping` and `ensure_loaded` as plain callables.

## Lifecycle

1. `main()` loads settings and configures logging. A bad setting ends the process with the key name.
2. `create_app()` builds resources without I/O.
3. The lifespan starts the worker and marks the process as started.
4. `/readyz` turns 200 when the database answers and the signing keys are loaded.
5. SIGTERM starts [the drain](foundations/concurrency-and-asyncio.md#shutdown).

## Why These Choices

| Choice | Reason |
|---|---|
| Resources are built in `create_app()`, not in the lifespan | Wiring is one readable function, and tests can build the real graph without a database. |
| Authentication is middleware, not a dependency | FastAPI parses the body before it resolves dependencies, and a dependency protects only the routes that name it. |
| Routes get use cases from a builder, not from `Depends` | The wiring stays in `main.py`, and mypy checks it. See [ADR 0004](decisions/0004-router-builders.md). |
| One process, on the event loop of the standard library | Limits, drain state and pool exist once. See [ADR 0003](decisions/0003-one-process-standard-loop.md). |
| Log records contain the code of a database error, and only the first line of other exceptions | Drivers quote the data, and parsers put it on the following lines. |
| `core` authorizes | A worker, a gRPC servicer and an HTTP route share the rule. |
| Our own body limit, load shedding and recovery | The built-in versions answer outside user middleware, in another format. |
| One advisory lock and one transaction for idempotency | A separate claim can stay behind after a crash. See [platform ADR 0001](../platform/decisions/0001-shared-contracts.md). |
| An asynchronous key cache in place of `PyJWKClient` | The library client blocks the event loop and drops its keys after a few minutes. |
| A polling loop in place of an in-memory queue | An in-memory queue loses accepted work when the process stops. PostgreSQL keeps it. |
| The worker checks its dependency after a failure | A deadlock and an outage raise the same exception, but only one of them is a defect. |
| Our own TLS context for PostgreSQL | The driver reads its authority from a variable or a home directory, not from the system. |
| A dead worker fails liveness | A pod that is alive and never ready is not restarted. |
| No global OpenTelemetry provider | Tests stay independent, and shutdown has one owner. |
| The process never reads `.env` | A local file cannot change a test or an image. |
| Exact package pins, a range for uv | The lock must be reproducible. One developer has one uv for many projects. |
| uv for environment, lock and build | One tool and one lock. `uv_build` checks the layout of a pure Python package. |
| Import Linter as a development dependency | It turns the most valuable rule into a gate. Ruff cannot see the package graph. |

## Common Failure Modes

| Symptom | Look at |
|---|---|
| a route knows about storage | move the decision into a use case behind a port |
| `main.py` grows with each feature | extract a constructor for the feature; keep rules out |
| tests pass and the deploy fails | the CI `container` and `integration` jobs |
| a worker loses work at shutdown | a commit before the effect, or a swallowed cancellation |
| requests stall under load | a blocking call on the event loop, or an unbounded fan-out |
| many short connections to a dependency | a client that is created for each call |
| the metrics bill grows | an identifier or raw path as an attribute |
| a setting fails only in production | a value that `config.py` does not check |
| mypy passes and a boundary is wrong | `Any` from a library without types |
| `/readyz` stays 503 after start | the `readiness check failed` record; it names the dependency |
| `MissingGreenlet` | `expire_on_commit`, or a lazy relationship |
| `No module named 'greenlet'` | the `asyncio` extra of SQLAlchemy |
| the start fails with `sslmode=verify-full` | the TLS option of `DATABASE_URL`; `sslrootcert` for a private authority |
| every audit record has the same `source` | `HTTP_TRUSTED_PROXIES` |
| every token gives 401 | `typ`, `iss` with or without a trailing slash, `aud`, `tenant_id` |
| narrow test runs exit 1 | `--cov` in `addopts` |
| plain-text log lines | uvicorn started without `log_config=None` |
| requests fail during a rollout | the drain delay, the readiness period and the grace period |
| metric names from an older convention | `OTEL_SEMCONV_STABILITY_OPT_IN` |
| the image works locally but gets no traffic | `HTTP_HOST` |

## Maintaining The Reference

- The orders slice is an example. Keep the other modules free of order rules, so that a new project can keep them unchanged.
- Test each claim in [the package map](reference/exampleservice/README.md#package-map).
- `./verify python` renames nothing. After a structural change, also run the commands of [the new-project checklist](checklists/new-project.md) with another name.

## Primary Sources

- [asyncio tasks and cancellation](https://docs.python.org/3/library/asyncio-task.html)
- [uv projects, locking and building](https://docs.astral.sh/uv/concepts/projects/)
- [FastAPI](https://fastapi.tiangolo.com/), [its telemetry](https://fastapi.tiangolo.com/advanced/opentelemetry/), and [uvicorn server behavior](https://uvicorn.dev/server-behavior/)
- [SQLAlchemy asyncio](https://docs.sqlalchemy.org/en/21/orm/extensions/asyncio.html) and [Alembic](https://alembic.sqlalchemy.org/en/latest/)
- [PyJWT](https://pyjwt.readthedocs.io/en/stable/) and [RFC 8725](https://www.rfc-editor.org/rfc/rfc8725.html)
- [pytest](https://docs.pytest.org/en/stable/), [mypy strict](https://mypy.readthedocs.io/en/stable/command_line.html#cmdoption-mypy-strict), [Ruff rules](https://docs.astral.sh/ruff/rules/)

Related: [shared constructs](foundations/shared-constructs.md), [framework selection](decisions/framework-selection.md), [CONTRIBUTING.md](CONTRIBUTING.md).
