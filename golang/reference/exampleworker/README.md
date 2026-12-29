# exampleworker

The messaging reference of the Go handbook. It consumes `widgets.widget.created.v1` and `widgets.widget.deleted.v1` from NATS JetStream, keeps a catalog in PostgreSQL and publishes `catalog.entry.added.v1` and `catalog.entry.removed.v1`.

## Run

Start PostgreSQL and NATS with [compose](../../templates/docker-compose.yml), or use your own. Then create the tables and the stream, and start the worker:

```bash
cp .env.example .env
set -a; . ./.env; set +a
go run ./cmd/exampleworker -migrate
make run
```

`/livez` and `/readyz` listen on HTTP port 8080.

## Send Dead Letters Again

A message goes to the `dead_letters` table after five failed attempts, or at once when it is invalid or a domain rule rejects it. A database outage never creates a dead letter. An event of the outbox goes there after the broker refused it five times. The metric `catalog.dead_letter.count` shows how many wait. Alert when it is above zero. The [metrics table](../../services/eventing-and-messaging.md#metrics) lists the other alerts.

1. Read the `class` and `reason` columns of `dead_letters`.
2. Fix the cause.
3. Publish up to 100 messages again: `exampleworker -redrive 100`. A message that the broker refuses stays, and the command continues with the next one. It then ends with exit code 1, and the log names each message that stayed.

The worker drops a message that it already processed, so a second redrive has no effect.

## Verify

```bash
make verify
TEST_DATABASE_URL='postgres://app:app@localhost:5432/app?sslmode=disable' make integration
```

`make verify` needs no database. The broker tests start a NATS server inside the test process.

## Package Map

| Path | Owns | Rules |
|---|---|---|
| `internal/messaging` | attempts, retry, dead letters, relay loop, and the interfaces for storage and broker | [eventing-and-messaging.md](../../services/eventing-and-messaging.md), [event contract](../../../platform/events.md) |
| `internal/events`, `api/events` | envelope and payload schemas | [event contract](../../../platform/events.md#envelope) |
| `internal/core` | the domain change | [package-design.md](../../foundations/package-design.md) |
| `internal/db` | inbox, outbox, dead letters, catalog, migrations | [database.md](../../services/database.md) |
| `internal/broker` | the only package that knows NATS | [eventing-and-messaging.md](../../services/eventing-and-messaging.md) |
| the other packages | the same as in exampleservice | [its package map](../exampleservice/README.md#package-map) |

## Points To Copy

- The inbox key has the consumer name, so several consumers can share a database.
- `Inbox.ProcessOnce` owns the transaction. An implementation cannot keep the mark of a failed change, so it cannot lose the event.
- `Inbox.Count` counts an attempt before the work. A failed check of the database means an outage: the worker pauses, returns its messages and takes the attempts back.
- One loop receives, and one worker handles all events of a subject.
- The consumer acknowledges only after a commit or a stored dead letter.
- The broker holds a message between attempts. The worker does not sleep with a message.
- One relay runs at a time, behind an advisory lock. `SKIP LOCKED` would let a second relay publish a later event of a subject first.
- `PutEntry` compares the `version` of the widget, because a retry and another instance can change the order.

## Not Included

- A schema registry. The payload schemas are files in `api/events`.
- Reading an event of another major version. Add its type to `events.Consumed` and to `Event.Decode`.
