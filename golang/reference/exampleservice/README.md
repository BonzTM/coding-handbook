# exampleservice

The HTTP and PostgreSQL reference of the Go handbook. It manages widgets of a tenant. To start a project from it, follow [the new-project checklist](../../checklists/new-project.md).

## Run

```bash
cp .env.example .env
make run
```

This starts without a database, a token or a collector. The service allows that only when `APP_ENV` is `development` or `test`.

```bash
curl -s localhost:8080/readyz -o /dev/null -w '%{http_code}\n'
curl -s -XPOST localhost:8080/widgets \
  -H 'Content-Type: application/json' -H 'Idempotency-Key: first-widget' \
  -d '{"name":"Widget One"}'
curl -s 'localhost:8080/widgets?pageSize=2'
```

Run the create a second time. The service returns the same body with `Idempotency-Replayed: true`.

[compose](../../templates/docker-compose.yml) runs the service with PostgreSQL. The binary has two more modes: `-migrate` applies the migrations and exits, and `-healthcheck` checks the local service.

## Verify

```bash
make verify
TEST_DATABASE_URL='postgres://app:app@localhost:5432/app?sslmode=disable' make integration
```

`make verify` needs no database. The integration suite creates a schema for each test and fails without `TEST_DATABASE_URL`.

## Package Map

| Path | Owns | Rules |
|---|---|---|
| `cmd/exampleservice` | modes, wiring | [project-setup.md](../../foundations/project-setup.md) |
| `internal/runtime` | start, drain, shutdown order | [context-and-concurrency.md](../../foundations/context-and-concurrency.md), [operations contract](../../../platform/operations.md#deadlines) |
| `internal/config` | environment variables, validation, secure start | [configuration.md](../../foundations/configuration.md), [.env.example](.env.example) |
| `internal/core` | use cases, roles, interfaces for storage | [package-design.md](../../foundations/package-design.md) |
| `internal/api/http` | routes, middleware, problems, idempotent writes | [http-services.md](../../services/http-services.md), [HTTP contract](../../../platform/http-contract.md) |
| `internal/auth` | access token validation, signing keys | [identity-and-access.md](../../operations/identity-and-access.md), [security contract](../../../platform/security.md) |
| `internal/db` | SQL, migrations, transactions, driver errors | [database.md](../../services/database.md) |
| `internal/telemetry` | loggers, OpenTelemetry, readiness | [observability.md](../../operations/observability.md) |
| `api/openapi.yaml` | the published contract | [contracts-and-compatibility.md](../../foundations/contracts-and-compatibility.md) |
| `testdata/platform-fixtures` | copies of the shared examples | [fixtures](../../../platform/fixtures/README.md) |

## Points To Copy

- `db.Postgres.Execute` takes an advisory lock, writes the widget and stores the response in one transaction. A crash, a timeout or a disconnect leaves the key free for a retry.
- `api/http.Server.handler` lists the middleware from outside to inside. Every failure has a request ID, an access record and a metric.
- The HTTP tests check each response against `api/openapi.yaml` and the shared fixtures.
- `runtime.Service.Run` keeps accepting requests while `/readyz` returns 503. The tests run this in fake time.

## Not Included

- Rate limiting. The gateway applies coarse limits. Add a limit per caller after `authenticate` when a specification asks for one.
- An update endpoint. A widget does not change, so it has no `version`. See [concurrent updates](../../../platform/http-contract.md#concurrent-updates).
