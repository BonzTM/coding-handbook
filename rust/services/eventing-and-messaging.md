# Eventing And Messaging

Rules for publishing and consuming events so that a crash, a retry, or a duplicate never corrupts state. The working example is [../reference/exampleworker/](../reference/exampleworker/).

## Default Approach

- Assume at-least-once delivery. Every consumer sees duplicates.
- Make processing idempotent before you add retries.
- Expect order only within one key.
- Publish through an outbox when a database write and an event belong together.
- Keep broker code behind a small trait. Choose the broker in a decision record.

### The Contract

Give each event one documented schema and these fields:

| Field | Purpose |
|---|---|
| `id` | identifies the event; consumers use it to drop duplicates |
| `type` | what happened, in the past tense: `widget.created` |
| `source` | the service that published it |
| `time` | when it happened, in UTC |
| `subject` | the entity, which is also the ordering key |

[CloudEvents](https://cloudevents.io/) defines a standard form of this envelope. Use it when other teams consume the events.

Ignore unknown fields when you decode. Reject an unknown `type`, because a consumer that skips events silently loses data. Evolve by adding fields.

### Settle By Ownership

[`broker.rs`](../reference/exampleworker/crates/service/src/messaging/broker.rs) defines a `Delivery` with two rules:

- `ack(self)` consumes the delivery, so it can happen once at most.
- Dropping a delivery without `ack` returns the message to the queue.

A panic, an early return, or a cancelled task then leads to a redelivery. No code path can lose a message by forgetting a step. Keep this property when you write an adapter for a real broker.

### Consumer Loop

[`consumer.rs`](../reference/exampleworker/crates/service/src/messaging/consumer.rs) does this for each message:

1. Decode and validate. Park an event that can never succeed.
2. Apply the change and record the event id in one transaction.
3. If a rule rejects the event, park it.
4. If storage fails, wait and try again until it works or the process stops.
5. Acknowledge.

- Acknowledge only after the change is durable.
- If parking fails, do not acknowledge. The event returns to the queue.
- If shutdown arrives during a retry wait, stop waiting and release the event.
- Set a time limit inside each adapter call. A call that never returns stops the stream and holds up the drain.

### Idempotent Processing

The projection takes the event and its id in one call: `apply(&event, at)`. In SQL, insert the id and apply the change in one transaction:

```sql
INSERT INTO processed_events (id) VALUES ($1) ON CONFLICT DO NOTHING;
-- zero rows inserted: a duplicate, so commit without applying the change
```

Do not split this into `is_duplicate()` and `mark_processed()`. A crash between the two loses the event or applies it twice.

Delete old ids after the broker's longest redelivery window.

### Retries And Dead Letters

Ask one question about each failure: is the event at fault, or the environment? `ApplyError` makes the projection answer it.

| Failure | Type | Action |
|---|---|---|
| malformed event, unknown type, broken rule | `InvalidEvent`, or `ApplyError::Rejected` from the projection | park it at once and continue |
| storage down, timeout, deadlock | `ApplyError::Storage` | retry without a limit on attempts |

Do not park after a number of attempts. During an outage of ten minutes, that rule parks every event that arrives. Someone must then replay all of them, after newer events have already been applied.

- Use exponential backoff with full jitter and a maximum. [`backoff.rs`](../reference/exampleworker/crates/core/src/backoff.rs) computes it as a pure function.
- A retry inside the loop blocks later events. That preserves order, and the later events would fail too.
- If you are unsure about a failure, choose `Storage`. A stuck consumer raises the lag alert and loses nothing while the broker retains the events.
- Alert on the age of the oldest waiting event, and on every parked event.

WARNING: A replayed event arrives after newer events for the same key. It can restore old state. Before you replay, check what happened to that key since. If replay must be safe without a check, put a version in the event and ignore one that is older than the stored version.

- A parked event keeps the original message and the reason, so an operator can replay it.
- An event can be parked twice, because the acknowledgement after parking can fail. Replay it once.

Brokers also limit how long a consumer can hold a message. In Kafka, [`max.poll.interval.ms`](https://kafka.apache.org/documentation/) sets that limit, and a consumer that exceeds it loses its partitions. The adapter must extend the deadline or keep polling while an event waits. The loop cannot do that for you.

### Ordering And Throughput

The reference handles one message at a time. To go faster, add partitions and replicas. Do not process one partition concurrently, unless you route each key to its own ordered queue.

### Transactional Outbox

Writing to the database and then publishing can fail between the two steps. Avoid that:

1. In the business transaction, insert the event into an `outbox` table.
2. A relay reads unsent rows in order, publishes them, and marks them sent.

[`outbox.rs`](../reference/exampleworker/crates/service/src/messaging/outbox.rs) shows the relay. It stops at the first failure so that later events never overtake earlier ones. A crash after publishing repeats the event, and the consumer drops the duplicate.

With several replicas, claim rows with `SELECT ... FOR UPDATE SKIP LOCKED`. That gives up strict order between replicas. If order matters, let one replica relay at a time, using an advisory lock.

### Tracing

Put the W3C trace context in the message headers when you publish. Set it as the parent of the consumer's span. One trace then covers both services.

### Choosing A Client

| Broker | Crate | Note |
|---|---|---|
| NATS JetStream | `async-nats` | asynchronous Rust client |
| Kafka | `rdkafka` | wraps the C library `librdkafka` |
| RabbitMQ | `lapin` | asynchronous Rust client |
| PostgreSQL only | the outbox table with `SKIP LOCKED` | enough for modest volume, with nothing new to operate |

Use the broker your platform already runs.

## Common Mistakes And Forbidden Patterns

- Acknowledging before the work is durable.
- "Exactly once" as a requirement for the broker. Get the effect with idempotent processing.
- Publishing from a request handler after the commit.
- Retrying an invalid event.
- Parking an event because storage was down.
- An endless retry of an event that a rule rejects.
- An event id or tenant id as a metric label.
- An unbounded in-memory queue between receiving and processing.
- A panic hidden by `catch_unwind` inside the loop. Let the task fail and the process restart.

## Verification And Proof

The tests in [`consumer.rs`](../reference/exampleworker/crates/service/tests/it/consumer.rs) and [`relay.rs`](../reference/exampleworker/crates/service/tests/it/relay.rs) prove each guarantee. Keep the same list for your own adapter:

- a redelivered event is applied once
- a storage outage parks nothing, and events are applied in order afterwards
- a rejected event is parked and later events still flow
- an invalid event is parked without a retry
- a failure to park keeps the event
- a panic keeps the event
- stopping during a wait keeps the event
- a failed publish keeps the record and the order

Run them again against the real broker. The in-memory one cannot prove its settings.

## Where To Go Next

- [../recipes/add-event-consumer.md](../recipes/add-event-consumer.md)
- [../recipes/add-event-publisher.md](../recipes/add-event-publisher.md)
