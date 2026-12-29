# exampleservice

The executable reference for the Python handbook: an orders API with PostgreSQL, token authentication, one outbound client and two background workers. New services start as a copy of this directory. See [the new-project checklist](../../checklists/new-project.md).

## Run It

```bash
docker compose up --wait
curl --fail http://127.0.0.1:8080/readyz
curl --fail http://127.0.0.1:8080/orders
docker compose down
```

To run the code from source, start only the database:

```bash
cp .env.example .env
docker compose up --wait postgres
uv run --env-file .env alembic upgrade head
make run
```

`POST /orders` needs a catalog at `CATALOG_BASE_URL`. Everything else works without one.

## Verify

```bash
make verify            # offline gate, the same as CI
make test-integration  # PostgreSQL in Docker
make openapi           # rewrite api/openapi.json after a contract change
```

## Package Map

| Path | Owns | Rules |
|---|---|---|
| `__main__.py`, `server.py`, `lifecycle.py` | process start, stop signal, drain order | [deadlines](../../../platform/operations.md#deadlines) |
| `main.py` | composition: the only module that knows every adapter | [project setup](../../foundations/project-setup.md) |
| `config.py` | validated settings; `DatabaseSettings` for migrations | [configuration](../../foundations/configuration.md) |
| `core/` | orders, authorization, audit events, ports | [package design](../../foundations/package-design.md) |
| `api/http/middleware.py`, `problems.py`, `health.py`, `idempotency.py` | request ID, access log, recovery, limits, authentication, errors, probes, the claim of a repeated write | [HTTP services](../../services/http-services.md) |
| `api/http/orders.py`, `dto.py` | the example routes and wire shapes | [serialization](../../foundations/serialization.md) |
| `clients/identity.py` | access-token checks and the signing-key cache | [add authentication](../../recipes/add-authentication.md) |
| `clients/catalog.py`, `http.py`, `metrics.py` | bounded and measured outbound calls with retries | [resilience](../../operations/resilience.md) |
| `db/`, `alembic/` | engine, tables, repository, idempotency, migrations | [database](../../services/database.md) |
| `telemetry/` | log format, audit stream, readiness, OpenTelemetry | [observability](../../operations/observability.md) |
| `workers/polling.py` | the supervised loop. It deletes expired idempotency records and refreshes the signing keys. | [add background worker](../../recipes/add-background-worker.md) |
| `tests/platform-fixtures/` | copies of [the shared examples](../../../platform/fixtures/README.md) | keep them identical |

The orders slice is example code: `core/models.py`, `core/ports.py`, `core/service.py`, `api/http/orders.py`, `api/http/dto.py`, `clients/catalog.py`, `db/orders.py` and their tests. Replace it with your first feature. Keep the rest.

## What It Does Not Show

- A message broker, an outbox, an inbox or dead letters. Follow [eventing and messaging](../../services/eventing-and-messaging.md) and prove the behavior in your project.
- gRPC. Follow [gRPC services](../../services/grpc-services.md).
- A client-credentials token for a call to another service of the suite. The catalog stands for an external vendor with an API key.
- Rate limits per caller. The gateway applies coarse limits; this service sheds load at `HTTP_CONCURRENCY`.
