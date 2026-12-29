# exampleservice

A complete HTTP service with PostgreSQL. It manages widgets and shows how the rules of the Rust handbook fit together.

## Run It

```bash
make run                 # in memory, no authentication, on 127.0.0.1:8080
```

```bash
curl -i localhost:8080/widgets -H 'content-type: application/json' \
  -H 'idempotency-key: demo-1' -d '{"id":"w1","name":"One"}'
curl localhost:8080/widgets/w1
curl 'localhost:8080/widgets?page_size=10'
curl localhost:8080/metrics
```

Repeat the first command. The answer is the same and carries `idempotency-replayed: true`.

With PostgreSQL:

```bash
docker run -d --name widgets-db -p 127.0.0.1:5432:5432 \
  -e POSTGRES_USER=app -e POSTGRES_PASSWORD=app -e POSTGRES_DB=app postgres:19.0-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8
export DATABASE_URL='postgres://app:app@localhost:5432/app?sslmode=disable'
cargo run -- migrate
APP_ENV=development AUTH_MODE=local-dev cargo run
```

Started with no settings, the service refuses to run. It needs a database and a token issuer. `STORAGE=memory` and `AUTH_MODE=local-dev` turn those off on purpose. Each logs a warning, and `AUTH_MODE=local-dev` also needs `APP_ENV=development` or `test`.

## Verify

```bash
make verify              # no database needed
make sqlx-check          # needs DATABASE_URL
make test-db             # needs DATABASE_URL
```

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `crates/core` | widget rules, authorization, paging, the storage trait, the in-memory store | [foundations/crate-and-module-design.md](../../foundations/crate-and-module-design.md), [foundations/data-modeling.md](../../foundations/data-modeling.md) |
| `crates/service/src/lib.rs` | startup, wiring, draining | [foundations/async-and-cancellation.md](../../foundations/async-and-cancellation.md) |
| `config.rs` | flags, environment variables, validation | [foundations/configuration.md](../../foundations/configuration.md) |
| `auth/` | JSON Web Token checks, and the task that refreshes the key set | [operations/security.md](../../operations/security.md) |
| `http/` | routes, error body, access log, audit records, connection limits | [services/http-services.md](../../services/http-services.md) |
| `db/`, `migrations/`, `.sqlx/` | pool, checked queries, schema | [services/database.md](../../services/database.md) |
| `maintenance.rs` | deletes expired idempotency keys | [recipes/add-background-worker.md](../../recipes/add-background-worker.md) |
| `telemetry.rs`, `metrics.rs` | logs, traces, Prometheus registry | [operations/observability.md](../../operations/observability.md) |
| `deny.toml`, `clippy.toml` | dependency and lint policy | [quality/linting.md](../../quality/linting.md) |

## Design Notes

- **Authorization is in `core`.** Every use case takes the caller first. A route cannot forget the check.
- **Another tenant's widget is "not found".** "Forbidden" would confirm that it exists.
- **The idempotency key commits with the widget.** A crash cannot separate them. A concurrent retry waits on the row lock. See [recipes/add-idempotent-write.md](../../recipes/add-idempotent-write.md).
- **One layer renders and logs every failure**, including timeouts, panics, and unknown routes.
- **Requests are recorded when they are dropped.** A client that disconnects still appears, with status 499.
- **The accept loop is our own.** `axum::serve` sets no timer, so a client could hold a connection open by sending its request slowly. The loop also keeps idle connections longer than the proxy does, and speaks HTTP/1.1 only. A client that reads slowly still holds a connection. A reverse proxy handles that.
- **`check-config` runs the same validation as startup.** It finds a missing issuer, a malformed database URL, and a typo in `RUST_LOG`. It opens no connection.
- **`migrate` is a separate command.** It needs no identity settings and can use a database role with more rights.

## What It Leaves Out

- Rate limits per caller. Use the gateway, or see [operations/resilience.md](../../operations/resilience.md).
- An OpenAPI file. Add one when clients outside the team need it.
- TLS. The platform terminates it. `examplegrpc` shows TLS in the process.
