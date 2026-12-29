# Recipe: Add Event Consumer

Use this when the service must react to an event from another system. Rules: [event contract](../../platform/events.md), [eventing-and-messaging.md](../services/eventing-and-messaging.md).

## Files To Touch

- `crates/core/src/` for the event type and the decision
- `crates/service/src/messaging/envelope.rs` for the JSON shape
- `crates/service/src/db/store.rs` for the change
- `crates/service/tests/it/`
- the [runbook](../templates/runbook.md) for dead letters

## Steps

1. Get the producer's contract: schema, id, ordering key, and order rule. Write down what is missing.
2. Add a variant to the change enum. The compiler then shows every place that must handle it.
3. Add the type to `CONSUMED`, and decode it in `envelope.rs`. Return `InvalidEvent` with a reason that contains no value.
4. Extend `decide` in `core`. Return `Rejected` when the event breaks a rule that stored state shows.
5. Apply the decision in `apply`, in the transaction that marks the event.
6. Run `migrate` in each environment. It updates the topics of the durable consumer.
7. Describe in the runbook how to read a dead letter, what to check, and how to redrive it.

## Invariants

- The mark and the change commit together.
- A message is acknowledged only after that commit, or after it is parked.
- Unknown attributes are ignored.
- An outage parks nothing. One bad event stops nothing.
- An older event never replaces newer state.

## Proof

- Domain tests cover the decision: first event, older version, broken rule.
- Tests with the fakes cover a duplicate, five failures, and an outage.
- A database test applies two events of one entity at the same time.
- `make verify` and `make test-integration`
