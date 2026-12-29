# Recipe: Add Event Consumer

Use this when the service must react to an event from another system.

## Files To Touch

- `crates/core/src/event.rs` for the event and its rules
- `crates/service/src/messaging/wire.rs` for the JSON shape
- the projection or store that applies it
- `crates/service/tests/it/consumer.rs`
- the [runbook](../templates/runbook.md) for dead letters

## Steps

1. Get the producer's contract: schema, id, ordering key, and delivery promise. Write down what is missing.
2. Add a variant to the event enum. The compiler then shows every place that must handle it.
3. Decode the new `type` in `wire.rs`. Return `InvalidEvent` for data that can never succeed.
4. Apply the event and record its id in one transaction. Report a duplicate as `Applied::Duplicate`.
5. Return `ApplyError::Storage` for a failure of the environment. Return `ApplyError::Rejected` when the event breaks a rule.
6. Set the backoff from configuration.
7. Extend the broker's acknowledgement deadline while an event waits for storage.
8. Describe in the runbook how to inspect a parked event, and what to check before a replay.

## Invariants

- The event id and the change commit together.
- The message is acknowledged only after that commit, or after it is parked.
- Unknown fields are ignored. Unknown types are parked.
- Work for one key stays in order.
- A storage outage parks nothing.

## Proof

- Tests cover a duplicate, a storage outage, a rejected event, and an invalid event.
- A test stops the consumer during a retry wait and finds the event in the queue.
- A run against the real broker kills the process in the middle of an event and sees it applied once.
- `make verify`

Example: [`messaging/consumer.rs`](../reference/exampleworker/crates/service/src/messaging/consumer.rs).
