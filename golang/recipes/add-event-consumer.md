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
3. Read the order rule in the schema of the event. For "newest wins", compare the entity `version` in the SQL statement. For "every event counts", hold the later events of the subject. See [the order of a subject](../services/eventing-and-messaging.md#keep-the-order-of-a-subject).
4. Create the broker subscription in the `-migrate` mode.
5. Add the alerts on the message age, the pause and the dead-letter count.

## Invariants

- The inbox record and the change are in one transaction.
- The change does nothing outside the transaction. Put an effect on another system into the outbox.
- The consumer acknowledges after the commit or after a stored dead letter.
- An attempt is counted before the work. An outage or a shutdown takes it back.
- `SHUTDOWN_GRACE` is longer than one attempt.

## Proof

- Unit tests: duplicate, transient failure, exhausted attempts, timeout, panic, invalid message, unknown type, failed dead-letter write, a long outage, one refused event between good ones.
- Integration tests: rollback, two deliveries at the same time, and the versions of one entity in random order.
- Stop the database for longer than the retry schedule. No dead letter, and each event has one effect.
