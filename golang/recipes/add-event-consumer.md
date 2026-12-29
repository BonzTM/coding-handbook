# Recipe: Add Event Consumer

Use this when the service must react to an event. Rules: [eventing-and-messaging.md](../services/eventing-and-messaging.md) and the [event contract](../../platform/events.md). Example: [exampleworker](../reference/exampleworker/README.md).

## Files To Touch

- `internal/events/`: the type in `Consumed` and in `Decode`
- `internal/core/`: the change
- `internal/db/`: the inbox and dead-letter tables, and the new statements of `Tx`
- `internal/messaging/` and `internal/broker/`, when the service has no consumer yet
- `docs/runbook.md`: the alert and the redrive command

## Steps

1. Add the event type and decode only the members that you use.
2. Write the change against `core.Tx`. Return `core.ErrRejected` when a rule refuses it and a retry cannot help.
3. Decide what an old event after a newer one does. Compare the event time or a version.
4. Create the broker subscription in the `-migrate` mode.
5. Add the alert on the dead-letter count.

## Invariants

- The inbox record and the change are in one transaction.
- The change does nothing outside the transaction. Put an effect on another system into the outbox.
- The consumer acknowledges after the commit or after a stored dead letter.

## Proof

- Unit tests: duplicate, transient failure, exhausted attempts, timeout, panic, invalid message, failed dead-letter write.
- Integration tests: rollback, and two deliveries at the same time.
- Restart the database under load. Each event has one effect.
