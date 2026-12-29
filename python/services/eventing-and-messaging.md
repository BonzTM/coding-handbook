# Eventing And Messaging

Publishing and consuming events in a Python service.

## Default Approach

[The event contract](../../platform/events.md) owns the envelope, names, evolution, delivery, retry schedule, dead letters and the default broker. This page owns the Python structure.

WARNING: The Python handbook has no reference for a broker, an outbox, an inbox or a dead-letter store. The reference service proves only the transaction, the claim with a lock and the polling loop. Prove the rest with the real broker before production.

### Placement

| Part | Place |
|---|---|
| fact and handler | `core/` |
| envelope and payload models | beside the broker adapter |
| outbox and inbox | `db/`, in the transaction of the change |
| broker connection, settlement, relay | `workers/` |
| payload schemas | `api/events/`, or `contracts/events/` in a suite |

Broker types never enter `core`. Choose the client library in an ADR.

### Records

| Record | Contains |
|---|---|
| outbox row | the complete serialized event, its subject, creation time and sent time |
| inbox row | [the consumer name](../../platform/events.md#consume), `source`, `id` and receive time. The first three are the primary key. |
| attempt row | the consumer name, `source`, `id` and the count. The attempt writes it in its own short transaction before the work. |
| dead letter | the original message, its destination, receive time, attempts, class and a safe reason. No stack trace, and no secret. |

Before you enable a dead-letter store, name its owner, its retention time, who may read it, and the redrive command.

### Publish

[The contract](../../platform/events.md#publish) owns the order and the end of a refused row.

1. The repository locks the row of the entity, then writes the change and the outbox row in one `transaction()`.
2. A relay pass takes `pg_try_advisory_xact_lock`, so that one replica publishes at a time. If it gets no lock, the pass ends. It reads one bounded batch in insert order, publishes it and marks the rows as sent.
3. Publishing inside this transaction is the one exception to the rule in [database](database.md#sessions-and-transactions). Keep the batch and its timeout below `idle_in_transaction_session_timeout`, or PostgreSQL ends the transaction.
4. The relay runs in [the polling worker](../recipes/add-background-worker.md).

### Consume

- Start a fixed number of consumer tasks in one task group. Set the prefetch limit of the broker to the same number.
- An event with an unknown `type` is [`invalid`](../../platform/events.md#retry-and-dead-letters). Look it up in a fixed table of handlers, and never skip it silently.
- Wrap each message in its own error boundary and its own `asyncio.timeout()`. One message never ends the task group.
- Insert into the inbox and apply the change in one `transaction()`.
- Settle after the commit. Return a decision from the handler: acknowledge, retry later, or dead-letter.
- [Count the attempt](../../platform/events.md#retry-and-dead-letters) in PostgreSQL before the work, not with the delivery count of the broker. A crash then counts too. If the count cannot be written, it is an outage.
- Separate [an outage from a failed message](../../platform/events.md#retry-and-dead-letters). The exception class does not tell, because `DependencyUnavailableError` also covers a deadlock and a statement timeout. After a failed attempt, call `ping()` once. If it fails, take the count back, stop fetching, return the held messages, fail `/readyz`, and call `ping()` again with waits up to 60 seconds, without a limit.
- At shutdown, stop fetching, finish the current messages inside the budget and settle them. Then cancel the rest and close the broker. When a task is cancelled, do not settle, and take the count back before the pool closes. [A shutdown is not an attempt](../../platform/events.md#retry-and-dead-letters). The broker delivers the message again.

### Order

[Process one message of a `subject` at a time](../../platform/events.md#ordering). Choose the consumer task from a hash of the `subject`. With several replicas, use the partitions of the broker, because a hash in one process does not order the others. For an event with a `version`, let the `UPDATE` compare it, and acknowledge an old one without a change. The event schema states if later events wait for a failed one.

### Replay

An operator starts a replay. It has a filter, a rate limit, a dry run, a stop switch and an audit record. First prove that the current code parses the old events. A replay takes the normal path through validation, the inbox and the metrics. Inbox retention must be longer than the oldest replay. Never send dead letters back automatically.

### Redrive

[The contract](../../platform/events.md#retry-and-dead-letters) owns the rules. In Python, the redrive is a command in `src/<app>/`, not a route.

- For one message at a time, oldest first, use one `transaction()`: publish it with a new broker message ID, delete the inbox and attempt rows of the consumer that failed, and mark the dead letter as sent.
- Filter these deletes by consumer name. The rows of the other consumers stay.
- `--dry-run` is the default. Each redrive writes an audit event.

### Broker Connection

[TLS that verifies the server](../../platform/security.md#service-to-service) is mandatory outside development. Check it in the settings, like `DatabaseSettings` does for PostgreSQL: refuse a plaintext scheme, and refuse credentials in the address. Keep them in their own `SecretStr` field.

### Telemetry

Log connect, receive, retry, dead-letter and stop events. Each record about one event has [`event_id`, `event_type` and `event_subject`](../../platform/operations.md#logs) in `extra`. Give publish, process and settle their own spans. Record received, succeeded, retried and dead-lettered messages, duplicates, failed acknowledgements, the handling time, the age of the oldest message and the age of the oldest outbox row. Mark replayed messages, so that they do not look like a delay. These three fields go into logs, never into metric attributes.

## Common Mistakes And Forbidden Patterns

- A publish after the commit without an outbox row. A crash between them loses the event.
- A strict model for a consumed event.
- A set in memory as the inbox, or an inbox key without the consumer name.
- A task for each message without a limit.
- A dead letter, or a counted attempt, while the database is down.
- `asyncio.sleep()` as the retry delay. It holds the message and its slot.
- A worker that is ready while it cannot receive.
- An event of an unknown type that is acknowledged without a dead letter.

## Verification And Proof

```bash
make test-integration
```

Run [the shared proofs](../../platform/events.md#verification-and-proof) against the real broker and PostgreSQL.

Related: [add event publisher](../recipes/add-event-publisher.md), [add event consumer](../recipes/add-event-consumer.md).
