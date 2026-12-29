# Eventing And Messaging

How a Rust worker consumes and publishes events. The [event contract](../../platform/events.md) owns the envelope, the retry schedule, the outage rule, and the order rule. This page says how Rust implements them.

## Default Approach

Start from [`exampleworker`](../reference/exampleworker/README.md). It has a NATS JetStream adapter and a PostgreSQL inbox, outbox, and dead-letter table.

| Part | Module |
|---|---|
| event types, and the decision what an event changes | [`crates/core`](../reference/exampleworker/crates/core/src/catalog.rs) |
| envelope and payloads | [`messaging/envelope.rs`](../reference/exampleworker/crates/service/src/messaging/envelope.rs), `api/events/` |
| attempts, dead letters, outage | [`messaging/consumer.rs`](../reference/exampleworker/crates/service/src/messaging/consumer.rs) |
| relay | [`messaging/relay.rs`](../reference/exampleworker/crates/service/src/messaging/relay.rs) |
| tables | [`db/`](../reference/exampleworker/crates/service/src/db/store.rs) |
| broker | [`nats.rs`](../reference/exampleworker/crates/service/src/nats.rs). No other module imports the client. |

### Settle By Ownership

[`Delivery`](../reference/exampleworker/crates/service/src/messaging/broker.rs) has two methods that take `self`: `ack` and `give_back`. A message is therefore settled at most once. A dropped delivery comes back when the broker's acknowledgement timeout ends. A panic or an early return can delay a message, but cannot lose it. Keep this property in another adapter.

### Consume

1. `begin_attempt` counts the attempt in its own transaction, before the work.
2. `apply` marks the event and changes the state in one transaction. One method owns both steps. With two methods, a crash between them loses the change or applies it twice.
3. The attempt runs in its own task with a time limit. A panic is then a failed attempt and not the end of the process.
4. After a failure, `check` asks storage for an answer. `StoreError` does not say whether storage is down or refuses this one event.

| `check` | Meaning | Action |
|---|---|---|
| fails | outage | return the message, stop receiving, fail `/readyz`, take the attempt back later |
| succeeds | the event is at fault | `give_back` with a delay, or a dead letter after the last attempt |

- Never retry inside the loop. The broker holds the message between attempts.
- The broker takes a message back when the consumer holds it for too long. Set its acknowledgement timeout above the limit of one attempt and the calls to storage around it. For Kafka, that is `max.poll.interval.ms`.
- Turn off the delivery limit of the broker. It also counts returned messages, and it drops a message without a record.
- Limit the length and the characters of each value that becomes a key, before the first write. A key that storage refuses cannot be counted.
- `park` also marks the event as finished. A failed acknowledgement then does not park it twice.
- An event whose type the consumer does not know is `invalid`. A consumer that skips it loses data without a trace.
- Name the rule in the reason of an invalid event, never the value. `serde_json` quotes the wrong value in its error text.

### Keep The Order Of A Widget

The loop handles one message at a time. Another replica and a delayed retry can still change the order. `decide` in `core` compares the version of the event with the stored one and ignores an older event. `apply` takes a transaction lock on the widget, because a new widget has no row to lock.

To go faster, add replicas. Within one process, route each subject to its own worker, because two events of one widget must not run at the same time.

If every event must be applied, such as an amount to add, a version check is not enough. Store the later events of that subject until the failed one is settled, and state this in the event schema.

### Publish

- `apply` inserts the event into the outbox in the transaction of the change. No code publishes from a handler.
- The relay holds an advisory lock for a batch. It stops at the first message that it cannot settle, and scans again at once after a full batch.
- End a slow batch between two messages, by the elapsed time, and commit. A `timeout` around the batch drops the marks of the sent messages, and the next scan sends them again. An outer `timeout` is only for storage that hangs. It must be much longer than that time plus one call and the commit.
- The batch sets `idle_in_transaction_session_timeout` for its own transaction. The shorter limit of a role would end the session while the broker is slow.
- After a failed publish, the relay asks the broker for an answer. NATS does not answer a publish to a denied subject, so a timeout alone does not show an outage.
- Delete rows by id, not by position. A transaction with a lower position can commit later.
- Send the event id as the message id. The broker then drops most second copies. The inbox of the consumer drops the others.

### Dead Letters And Clean-Up

- `exampleworker redrive <limit>` publishes dead letters again, oldest first, and starts a new count. Document it in the [runbook](../templates/runbook.md).
- It uses one transaction and a new message id for each letter. With one transaction for all, a failure restores the inbox records of messages that the broker already has, and the consumer ignores them. With the old id, the broker drops the message as a duplicate.
- A message that the broker refuses stays parked, and the others continue. The command then exits with 1 and names each message that stayed. It stops at once only when the broker does not answer.
- It resets only the inbox record of its own consumer. Another consumer would apply the event twice.
- Delete inbox rows in batches, and only after the time that the broker keeps a message.

### Metrics

Alert on these. A consumer that waits for storage reports no failure, so the age is the first sign.

| Question | Metric in the reference |
|---|---|
| how far is the consumer behind | age of the oldest waiting message |
| is there an outage | consumer paused |
| what waits for a person | number of dead letters |
| does the relay work | age of the oldest outbox row |

### Choosing A Client

| Broker | Crate | Note |
|---|---|---|
| NATS JetStream | `async-nats` with `aws-lc-rs` | the default when the platform has no broker. Its default features bring in `ring`, which `deny.toml` rejects |
| Kafka | `rdkafka` | wraps the C library `librdkafka`. It has no delayed redelivery: keep the waiting messages in a table |
| RabbitMQ | `lapin` | use quorum queues, and turn off `delivery-limit` |
| none, PostgreSQL only | `sqlx` | a job table that workers read with `FOR UPDATE SKIP LOCKED`. It suits a modest volume of work whose order does not matter |

Implement `Broker` and `Delivery` for another client. Record the choice in a decision record.

## Common Mistakes And Forbidden Patterns

- An acknowledgement before the commit, or after a failed dead-letter write.
- "Exactly once" as a requirement for the broker. The inbox gives that effect.
- An unbounded queue in memory between receiving and processing.
- An unlimited retry of a storage error. One bad event then stops the consumer.
- A dead letter for a message that failed only because storage was down.
- `sleep` while the consumer holds a message.
- `is_duplicate()` and `mark_processed()` as two calls.
- An event id, subject, or tenant as a metric label.
- An in-memory inbox or outbox outside a test.
- `timeout` around a transaction that has already sent something.

## Verification And Proof

- [`consumer.rs`](../reference/exampleworker/crates/service/tests/it/consumer.rs) and [`outage.rs`](../reference/exampleworker/crates/service/tests/it/outage.rs) run on a paused clock with a broker double that redelivers. Keep each case for your own store: duplicate, failed attempt, hang, panic, crash, invalid event, failed dead-letter write, late retry, long outage. Then run the duplicate, the delayed return, and a killed process against the real broker. A double cannot prove its acknowledgement time and its delivery limit.
- [`postgres.rs`](../reference/exampleworker/crates/service/tests/it/postgres.rs) proves the rollback, concurrent events of one widget, one relay at a time, a slow broker, and a redrive with a refused message, a lost answer, and a broker that goes away, on a real database. [`relay.rs`](../reference/exampleworker/crates/service/tests/it/relay.rs) proves that a slow batch sends nothing twice.
- [`worker.rs`](../reference/exampleworker/crates/service/tests/it/worker.rs) sends an event through a real broker, the built binary, and a real database.

```bash
make test               # needs nothing external
make test-integration   # needs DATABASE_URL and NATS_URL
```
