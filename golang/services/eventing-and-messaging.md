# Eventing And Messaging

How a Go worker consumes and publishes events. The envelope, the retry schedule and the delivery rules are in the [event contract](../../platform/events.md). This page says how Go implements them.

## Default Approach

Start from [exampleworker](../reference/exampleworker/README.md). It has a NATS JetStream adapter and a PostgreSQL inbox, outbox and dead-letter store.

| Part | Owner |
|---|---|
| envelope, payload types, schema files | `internal/events`, `api/events` |
| attempts, classes, settlement, relay loop | `internal/messaging` |
| inbox, outbox, dead letters | `internal/db` |
| broker | `internal/broker`. No other package imports the client. |
| the change itself | `internal/core` |

### Consume

```go
type Inbox interface {
	ProcessOnce(ctx context.Context, source, id string,
		apply func(context.Context, core.Tx) error) (duplicate bool, err error)
}
```

- One method owns the transaction. If the record and the change were two calls, an implementation could keep the record of a failed change, and the next delivery would drop the event.
- The consumer runs `apply` with the attempt timeout, recovers a panic, and classifies the error. A timeout is a failed attempt.
- The adapter asks the broker for a delayed redelivery. The worker never sleeps with a message.
- Do not give the broker an attempt limit. The consumer counts and stores the dead letter. A broker that stops alone drops the message without a record.
- A retry can change the order of two events of one entity. Compare the event time, or a version, before you overwrite newer state.

### Publish

- `Tx.Announce` writes the event in the transaction of the change. No code publishes from a handler.
- One relay runs at a time behind an advisory lock. `FOR UPDATE SKIP LOCKED` with several relays would break the order of one subject. If one relay is too slow, partition the outbox by subject.
- The relay deletes exactly the rows that it sent. A transaction with a lower position can commit later, so a delete by range can lose an event.
- Send the event ID as the message ID of the broker. It drops most second copies. The inbox of the consumer drops the others.

### Dead Letters

- The store is a table, so it survives a broker problem and an operator can query it.
- `-redrive N` publishes messages again. Document it in the [runbook](../templates/runbook.md).
- Delete inbox records after the longest time that the broker keeps a message.

### Another Broker

Write another `internal/broker` that implements `messaging.Receiver`, `messaging.Delivery` and `messaging.Publisher`. If the broker has no delayed redelivery, keep the waiting messages in a table, and record the choice in an ADR. Do not block a partition with a sleep.

## Common Mistakes And Forbidden Patterns

- An acknowledgement before the commit, or after a failed dead-letter write.
- An in-memory inbox or outbox outside a test.
- A payload type that rejects unknown members.
- Two handlers for one event type in one consumer. The inbox record belongs to both, so the second one never runs.
- A message ID, subject or tenant as a metric attribute.

## Verification And Proof

- Unit tests run the consumer in fake time with a broker double that redelivers. They cover a duplicate, a transient failure, five failures, a panic, an attempt that hangs, an invalid message and a failed dead-letter write.
- Integration tests prove the rollback, two concurrent deliveries, two relays and a late commit on a real database.
- Restart the database while messages arrive. Every event must have exactly one effect.
