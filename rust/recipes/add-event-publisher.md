# Recipe: Add Event Publisher

Use this when other systems must learn about a change. Rules: [event contract](../../platform/events.md), [eventing-and-messaging.md](../services/eventing-and-messaging.md#publish).

## Files To Touch

- `api/events/<type>.schema.json`
- `crates/service/src/messaging/envelope.rs` for the payload
- `crates/service/migrations/` for the outbox table, once per service
- `crates/service/src/db/` for the insert
- tests for the transaction and the payload

## Steps

1. Name the event after what happened, with a major version: `catalog.entry.added.v1`. Write its schema, and state the order rule in it.
2. Choose the subject. It is the ordering key, usually the entity id.
3. Copy the `outbox_events` table, [`outbox.rs`](../reference/exampleworker/crates/service/src/db/outbox.rs), and [`relay.rs`](../reference/exampleworker/crates/service/src/messaging/relay.rs) if the service has none.
4. Insert the event in the transaction of the change, after you lock the entity. The order in the outbox then matches the order of the changes.
5. Put the current trace context into the `traceparent` attribute.
6. Add the topic to the stream in the broker adapter, and run `migrate`.

## Invariants

- The event exists if and only if the change committed.
- The id is stable. A repeated publish sends the same id.
- The body contains only what consumers need. Personal data needs a reason.
- A row disappears only after the broker has stored the message, or as a dead letter.

## Proof

- A database test rolls the change back and finds no outbox row.
- A test compares the members of the payload with the schema file.
- The age of the oldest outbox row is on a dashboard.
- `make verify` and `make test-integration`
