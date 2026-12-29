# exampleworker

The messaging reference. It consumes `widgets.widget.created.v1` and `widgets.widget.deleted.v1` from NATS JetStream, keeps a catalog in PostgreSQL, and publishes `catalog.entry.added.v1` and `catalog.entry.removed.v1`.

## Run It

```bash
docker run -d --name worker-db -p 127.0.0.1:5432:5432 \
  -e POSTGRES_USER=app -e POSTGRES_PASSWORD=app -e POSTGRES_DB=app \
  postgres:19.0-alpine@sha256:6b82e2d3451fb17269ec8993e3aaad8e02f8d729c8c207a0a3cb83a3e938b6b8
docker run -d --name worker-nats -p 127.0.0.1:4222:4222 \
  nats:2.15.4-alpine@sha256:fa092d225d8f01cf6a2e8dd0cb51f2dc9457a4cabc47996c18eb1c0bd79aa523 -js
export APP_ENV=development LOG_FORMAT=text NATS_URL=nats://localhost:4222
export DATABASE_URL='postgres://app:app@localhost:5432/app?sslmode=disable'
cargo run -- migrate     # tables, stream, and durable consumer
make run
```

## Send Dead Letters Again

A message is parked after five failed attempts, or at once when it is invalid or a rule rejects it. An outage of the database parks nothing.

1. Read `class` and `reason` in the `dead_letters` table.
2. Fix the cause.
3. Run `exampleworker redrive 100`. It publishes up to 100 messages again, oldest first. If the broker refuses one, it stays, and the command exits with 1 and names it. The worker ignores an event that it already applied.

## Verify

```bash
make verify              # needs nothing external
make test-integration    # needs DATABASE_URL and NATS_URL
```

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `crates/core` | event types, the decision what an event changes, the backoff | [data-modeling.md](../../foundations/data-modeling.md) |
| `messaging/` | attempts, dead letters, outage, relay, and the traits for broker and storage | [eventing-and-messaging.md](../../services/eventing-and-messaging.md), [event contract](../../../platform/events.md) |
| `db/`, `migrations/`, `.sqlx/` | inbox, catalog, outbox, dead letters | [database.md](../../services/database.md) |
| `nats.rs` | the only module that knows the broker | [eventing-and-messaging.md](../../services/eventing-and-messaging.md#choosing-a-client) |
| `api/events/` | schemas of the published events | [contracts-and-compatibility.md](../../foundations/contracts-and-compatibility.md) |
| `maintenance.rs` | backlog metrics, and the purge of old inbox rows | [add-background-worker.md](../../recipes/add-background-worker.md) |
| `lib.rs` | supervision and draining | [async-and-cancellation.md](../../foundations/async-and-cancellation.md) |

## Design Notes

- **Attempts are counted before the work.** An event that ends the process is parked after five tries, too.
- **A failed attempt asks storage for an answer.** The error alone does not show an outage.
- **The version decides, not the order of arrival.** Retries and other replicas can reorder events.
- **One relay works at a time.** `SKIP LOCKED` would let a second one publish a later event first.

## What It Leaves Out

- A schema registry. The schemas are files.
- Parallel handling inside one process. Add replicas.
