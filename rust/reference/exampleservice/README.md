# exampleservice

A complete HTTP service with PostgreSQL. It manages widgets and shows how the rules of the Rust handbook fit together.

## Run It

```bash
make run                 # in memory, no authentication, on 127.0.0.1:8080
```

```bash
curl -i localhost:8080/widgets -H 'content-type: application/json' \
  -H 'idempotency-key: demo-1' -d '{"name":"One"}'
curl 'localhost:8080/widgets?pageSize=10'
```

Repeat the first command. The answer is the same and carries `idempotency-replayed: true`.

With PostgreSQL:

```bash
docker run -d --name widgets-db -p 127.0.0.1:5432:5432 \
  -e POSTGRES_USER=app -e POSTGRES_PASSWORD=app -e POSTGRES_DB=app \
  postgres:19.0-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8
export APP_ENV=development DATABASE_URL='postgres://app:app@localhost:5432/app?sslmode=disable'
cargo run -- migrate
AUTH_ENABLED=false cargo run
```

To use tokens, start the [local identity provider](../../../platform/local-identity/README.md) and set `AUTH_ISSUER` and `AUTH_AUDIENCE` instead of `AUTH_ENABLED`.

Without settings, the service refuses to run. It needs a database that proves its identity, and a token issuer. `STORAGE=memory`, `AUTH_ENABLED=false`, and a weaker `sslmode` need `APP_ENV=development` or `test`.

## Verify

```bash
make verify              # no database needed
make test-integration    # needs DATABASE_URL
make openapi-breaking    # compares api/openapi.json with BASE, needs Docker
```

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `crates/core` | widget rules, authorization, paging, idempotency, the storage trait, the in-memory store | [crate-and-module-design.md](../../foundations/crate-and-module-design.md), [data-modeling.md](../../foundations/data-modeling.md) |
| `lib.rs`, `tasks.rs`, `shutdown.rs` | startup, supervision, draining | [async-and-cancellation.md](../../foundations/async-and-cancellation.md) |
| `config/` | flags, variables, secrets, validation | [configuration.md](../../foundations/configuration.md) |
| `auth/` | access token checks, and the task that refreshes the keys | [security.md](../../operations/security.md) |
| `http/` | routes, problem documents, access log, audit records, connection limits | [http-services.md](../../services/http-services.md) |
| `api/openapi.json` | the published contract, generated | [contracts-and-compatibility.md](../../foundations/contracts-and-compatibility.md) |
| `db/`, `migrations/`, `.sqlx/` | pool, checked queries, schema | [database.md](../../services/database.md) |
| `maintenance.rs` | deletes expired idempotency keys | [add-background-worker.md](../../recipes/add-background-worker.md) |
| `telemetry/`, `metrics.rs` | logs, traces, metrics | [observability.md](../../operations/observability.md) |
| `deny.toml`, `clippy.toml` | dependency and lint policy | [linting.md](../../quality/linting.md) |

## Design Notes

- **Authorization is in `core`.** Every use case takes the caller first. The route checks the role before that, so a caller without it gets 403 even for an invalid body.
- **Another tenant's widget is "not found".** "Forbidden" would confirm that it exists.
- **The idempotency key and the reply commit with the widget.** A crash cannot separate them. See [add-idempotent-write.md](../../recipes/add-idempotent-write.md).
- **Requests are recorded when they are dropped.** A client that disconnects still appears, with status 499.
- **The accept loop is our own**, because `axum::serve` sets no timer. See [server limits](../../services/http-services.md#server-limits).
- **`check-config` runs the same validation as startup.** It opens no connection.
- **`migrate` is a separate command.** It needs no identity settings and uses the database user that owns the schema.

## What It Leaves Out

- Rate limits per caller. Use the gateway, or see [resilience.md](../../operations/resilience.md#limiting-work).
- TLS. The platform terminates it. `examplegrpc` shows TLS in the process.
