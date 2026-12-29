# Recipe: Add Event Publisher

Use this when other systems must learn about a change.

## Files To Touch

- the event's schema and documentation
- `crates/service/migrations/` for the outbox table, once per service
- `crates/service/src/db/` for the insert
- `crates/service/src/messaging/outbox.rs` for the relay
- tests for the transaction and the relay

## Steps

1. Name the event after what happened: `order.paid`. Write its schema and an example.
2. Choose the ordering key, usually the entity id.
3. Create the outbox table if it does not exist: `id`, `topic`, `key`, `body`, `headers`, `created_at`, `sent_at`.
4. Insert the event in the same transaction as the business write.
5. Store the current trace context in `headers`.
6. Let the relay publish it. Do not publish from the handler.
7. With several replicas, take an advisory lock around the scan if order matters. Otherwise claim rows with `FOR UPDATE SKIP LOCKED`.
8. Delete sent rows after a retention period.

## Invariants

- The event exists if and only if the change committed.
- The id is stable. A repeated publish sends the same id.
- The body contains only what consumers need. Personal data needs a reason.
- The relay marks a row as sent only after the broker confirms it.

## Proof

- A database test rolls back the write and finds no outbox row.
- A relay test fails a publish and finds the record still pending, in order.
- A contract test compares the body with the documented example.
- A metric shows the age of the oldest pending row.
- `make verify`

Example: [`messaging/outbox.rs`](../reference/exampleworker/crates/service/src/messaging/outbox.rs).
