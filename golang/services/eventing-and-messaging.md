# Eventing And Messaging

How a Go worker consumes and publishes events. The envelope, the retry schedule, the outage rule and the order rule are in the [event contract](../../platform/events.md). This page says how Go implements them.

## Default Approach

Start from [exampleworker](../reference/exampleworker/README.md). It has a NATS JetStream adapter and a PostgreSQL inbox, outbox and dead-letter store.

| Part | Owner |
|---|---|
| envelope, payload types, schema files | `internal/events`, `api/events` |
| attempts, classes, outage, relay loop | `internal/messaging` |
| inbox, outbox, dead letters | `internal/db` |
| broker | `internal/broker`. No other package imports the client. |
| the change itself | `internal/core` |

### Consume

One row of `inbox_events` holds the attempts and the result of an event for one consumer. The key is the consumer name, `source` and `id`, so several consumers can share a database. The name is the one of the broker subscription. A new name processes every event again that the broker still has.

1. `Count` adds an attempt in its own transaction, before the work. A process that crashes on a message therefore also stops after five attempts.
2. `ProcessOnce` marks the event and applies the change in one transaction. One method owns that transaction. With two methods, an implementation could keep the mark of a failed change, and the next delivery would drop the event.
3. After a failure, `Ping` decides what it means. The class of a storage error does not tell whether the store is down or refuses this event.

| `Ping` | Meaning | Action |
|---|---|---|
| fails | outage | return the message, stop receiving, take the attempt back later |
| succeeds | failure of the message | broker redelivers after the delay, or a dead letter after five attempts |

- The adapter asks the broker for a delayed redelivery. The worker never sleeps with a message.
- Do not give the broker an attempt limit. It counts returned messages too, and it drops a message without a record.
- Check each attribute that becomes a key before the first write: length, control characters. A value that the database refuses looks like an outage and stops the consumer.
- An attempt that the shutdown cancels does not count.
- `withEvent` puts `event_id`, `event_type` and `event_subject` into the context, so every record about one event has them. Pass that context to each log call.

### Keep The Order Of A Subject

Parallel workers and retries both change the order.

- One loop receives and hands each message to the worker of its subject. Two events of one subject never run at the same time in one process.
- Other instances and retries can still reorder. The change therefore compares the entity `version` in SQL and ignores an older one. See `PutEntry` in [queries.sql](../reference/exampleworker/internal/db/queries.sql).
- If every event must be applied, such as an amount to add, the version check is not sufficient. Store the later events of that subject until the failed one is settled, and state that rule in the schema.
- The schema of each event says which rule its consumers follow.

### Connect To The Broker

`NATS_URL` is a list of `tls://` URLs. `internal/config` refuses `nats://` outside development and test. It refuses a user, a password or a token in the address everywhere, because an address appears in logs and errors. Put the credentials in the file of `NATS_CREDENTIALS_FILE`. The client verifies the certificate of the server.

### Publish

- `Tx.Announce` writes the event in the transaction of the change. No code publishes from a handler.
- One relay runs at a time behind an advisory lock. `FOR UPDATE SKIP LOCKED` with several relays would break the order of one subject. If one relay is too slow, partition the outbox by subject.
- The relay deletes exactly the rows that it sent. A transaction with a lower position can commit later, so a delete by range can lose an event.
- The relay waits for the broker inside its transaction. `LimitIdleTime` therefore raises `idle_in_transaction_session_timeout` for this transaction only. With the limit of the pool, PostgreSQL ends the session while a slow broker answers, and undoes the deletions and the refusals. A batch ends after 10 seconds, and its commit has its own time after that.
- After a failed publish, the relay asks the broker for the stream. If the stream answers, the broker refused this event. The fifth refusal moves the event to the dead letters, and the relay continues behind it. If the stream does not answer, nothing counts, and the relay waits.
- Send the event ID as the message ID of the broker. It drops most second copies. The inbox of the consumer drops the others.

### Dead Letters

- The store is a table, so it survives a broker problem and an operator can query it.
- A stored dead letter resets the attempts, and only for its own consumer. The other consumers keep their mark and drop the second copy.
- `-redrive N` publishes up to N messages again, the oldest first, one in each transaction. If the broker answers but refuses a message, that one stays, the log names it, and the command continues. It then ends with exit code 1. If the broker does not answer, the command stops at once. Run it again: the letters that are left stay in the table. Each message gets a new broker ID. With the ID of the event, the broker drops it as a duplicate, and the event is lost. Document it in the [runbook](../templates/runbook.md).
- Delete inbox records after the longest time that the broker keeps a message.

### Metrics

| Metric | Question |
|---|---|
| `catalog.message.processed` by `outcome` | what happens to the messages, including retries |
| `messaging.process.duration` | how long an attempt takes |
| `catalog.message.age` | how far the worker is behind. It is the first sign. |
| `catalog.consumer.paused` | is there an outage |
| `catalog.dead_letter.count` | what waits for a person |
| `catalog.outbox.age`, `catalog.event.published` by `outcome` | does the relay work, and does the broker refuse an event |

Alert on the age, the pause, the dead letters and the outbox age.

### Another Broker

Write another `internal/broker` that implements `messaging.Receiver`, `messaging.Delivery` and `messaging.Publisher`. If the broker has no delayed redelivery, keep the waiting messages in a table, and record the choice in an ADR. Do not block a partition with a sleep.

## Common Mistakes And Forbidden Patterns

- An acknowledgement before the commit, or after a failed dead-letter write.
- The delivery count of the broker as the number of attempts.
- An in-memory inbox or outbox outside a test.
- A payload type that rejects unknown members or an unknown [enum value](../foundations/data-modeling.md#enums). Each such event becomes a dead letter.
- A handler that skips an unknown event type. The type is `invalid`, and the event becomes a dead letter.
- Two handlers for one event type under one consumer name. The inbox record belongs to both, so the second one never runs.
- A message ID, subject or tenant as a metric attribute.

## Verification And Proof

- Unit tests run the consumer in fake time with a broker double that redelivers: duplicate, transient failure, five failures, panic, crash, hang, invalid message, failed dead-letter write, and an outage longer than the retry schedule.
- One unit test sends an event that the store always refuses. It ends as `exhausted`, and the later events are processed.
- One unit test counts the events of one subject that run at the same time.
- Two consumers with one database both apply an event. A refused outbox event becomes a dead letter, and an outage of the broker does not create one.
- One integration test lets a redrive fail on its second message, with and without a stored copy in the broker, and runs it again at once. Every event arrives, and the other consumer applies none again.
- With three dead letters and a refused first one, the other two arrive, and the log names the first one. Without a broker, the redrive stops after one call.
- Integration tests prove the rollback, two concurrent deliveries, the versions in random order, two relays and a late commit on a real database.
- Stop the database for three minutes while messages arrive. No dead letter may appear, and every event must have exactly one effect.
