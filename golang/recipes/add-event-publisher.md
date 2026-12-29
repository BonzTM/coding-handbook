# Recipe: Add Event Publisher

Use this when a change must become known to other services. Rules: [eventing-and-messaging.md](../services/eventing-and-messaging.md) and the [event contract](../../platform/events.md). Example: [exampleworker](../reference/exampleworker/README.md).

## Files To Touch

- `api/events/<type>.schema.json`
- `internal/events/`: the type and the encoder
- `internal/core/`: the use case calls `Tx.Announce`
- `internal/db/`: the outbox table and `Drain`
- `cmd/<app>/main.go`: the relay as a task

## Steps

1. Name the fact: `<domain>.<entity>.<past-tense>.v1`. Write its schema.
2. Add a field to the domain fact and encode it. Put only what a consumer needs in `data`, and the `version` of the entity after the change. Write the order rule for consumers into the `description` of the schema.
3. Call `Announce` in the transaction of the change.
4. In a service without an outbox, copy the table, `Drain` and `messaging.Relay` from the reference, and start the relay in `main`.
5. Send the event ID as the message ID of the broker.

## Invariants

- No publish outside the relay.
- The event carries the tenant and the trace of the change.
- Consumers get an event at least once.

## Proof

- A test compares the encoded event with the platform fixture and with its schema.
- An integration test rolls the change back and finds no event.
- An integration test fails the second publish and finds the first event gone and the others kept in order.
- An integration test refuses one event five times and finds it in the dead letters, with the later events published.
