# Event Contract

The shape and delivery rules of every message between services.

## Default Approach

### Envelope

Use [CloudEvents 1.0](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) in structured JSON mode, with content type `application/cloudevents+json`.

| Attribute | Rule |
|---|---|
| `specversion` | `"1.0"` |
| `id` | UUIDv7. The consumer uses `source` plus `id` to detect duplicates. |
| `source` | `/<service-name>` |
| `type` | `<domain>.<entity>.<past-tense-fact>.v<major>`, for example `orders.order.placed.v1` |
| `subject` | entity identifier. Use it as the ordering key. |
| `time` | RFC 3339 UTC time of the fact |
| `datacontenttype` | `application/json` |
| `traceparent` | from the [distributed tracing extension](https://github.com/cloudevents/spec/blob/main/cloudevents/extensions/distributed-tracing.md) |
| `tenantid` | extension attribute. CloudEvents attribute names allow only lowercase letters and digits. |
| `data` | the payload, in the same JSON rules as [http-contract.md](http-contract.md) |

### Evolution

- A new enum value follows the [same rule](http-contract.md#versions-and-compatibility) as in a response.
- Adding a property to `data` is compatible. Consumers ignore unknown attributes and properties.
- For a breaking change, publish a new `type` with the next major number. Publish both until no consumer reads the old one.
- Store each payload schema at `contracts/events/<type>.schema.json`. See [suite.md](suite.md).

### Publish

- Write the event to an outbox table in the same transaction as the state change.
- Lock the row of the entity before you insert the event. The outbox order then matches the order of the changes.
- One relay publishes at a time. It takes an advisory lock and reads the rows in order. Two relays with `SKIP LOCKED` can publish a later event of a `subject` first.
- The relay may publish inside its transaction. This is the only exception to "no network call in a transaction": no request waits for its lock, and each batch has a time limit. Set `idle_in_transaction_session_timeout` in this transaction above the time of one publish and one broker check, for example 15 seconds. The shorter limit of the pool ends the session in between, and PostgreSQL then undoes the marks and the refusal counts. The time limit of the batch stops the next publish, but it must not cancel the commit. A cancelled commit sends the same events again on every run.
- If the broker answers but refuses one row five times, move the row to the dead letters and alert. Otherwise it blocks every row behind it.
- Delivery is at least once. A relay can publish a row twice after a crash.

### Consume

1. Parse the envelope.
2. Start a transaction.
3. Insert the consumer name, `source` and `id` into the inbox. If the row exists, commit and acknowledge. Without the consumer name, the second consumer in one database loses the event.
4. Apply the change in the same transaction.
5. Commit.
6. Acknowledge.

Let the broker client hold only as many messages as the consumer processes at the same time. A message that waits in the process loses its acknowledgement time and is delivered again.

Acknowledge a message only after its result is durable. A durable result is a commit or a stored dead letter. If the dead-letter write fails, do not acknowledge.

### Retry And Dead Letters

Separate a failure of one message from an outage.

| Failure | Example | Action |
|---|---|---|
| message | a bug on this payload, a deadlock, a rejected call for this entity | count an attempt |
| outage | the consumer's database or a dependency of every message is unreachable | do not count an attempt |

- Count attempts in the consumer's own database, in a short transaction before the work. If that write fails, it is an outage. A process that crashes on a message then also stops after five attempts. Do not use the delivery count of the broker, because it also counts messages that were returned in an outage.
- After a failed attempt, check the dependency once. If the check fails, it is an outage: take the count back. Do not decide by the error class alone.
- For a message, make five attempts in total. The four waits have ceilings of 1, 4, 16 and 60 seconds, with full jitter.
- In an outage, stop fetching and return held messages to the broker. Report not ready. Check the dependency with waits up to 60 seconds, without a limit, and resume when it answers. If an outage counted, every message that arrives in it would become a dead letter, and a later replay would break the order.
- Alert on an outage and on the age of the oldest message.
- Use the delayed redelivery of the broker. Do not hold the message in a sleep.
- One attempt has a timeout of 10 seconds. A timeout counts as an attempt. Process shutdown does not.
- Dead-letter classes are `invalid` (cannot parse or validate), `permanent` (a domain rule rejects it) and `exhausted` (no attempts left).
- `invalid` and `permanent` go to the dead-letter store at once.
- Alert on dead-letter depth. Every service has a documented redrive command.
- An event whose type the consumer does not know is `invalid`. A consumer that skips it loses data without a trace.
- Redrive one message in each transaction, oldest first. Give it a new broker message ID, or the broker drops it as a duplicate and the event is lost. Reset only the inbox record of the consumer that failed, or the other consumers apply the event again. If the broker answers but refuses one message, keep it, continue with the next one, and end with a nonzero exit code that names each message that stayed. Stop at once only when the broker does not answer.

### Ordering

- Promise order only for one `subject`. Do not promise global order.
- Process one message of a `subject` at a time. More workers on one stream reorder it. Partition the work by `subject`.
- A delayed retry lets later events of the same `subject` overtake. Put the entity `version` in `data` and apply only a newer one. If every event must be applied, hold the later events of that `subject` until the failed one is settled. The event schema states which rule applies.

### Broker

Take the broker from the specification. If the specification is silent, use NATS JetStream and record an ADR.

## Common Mistakes And Forbidden Patterns

- A strict parser that rejects an added property.
- An inbox insert in a different transaction from the change.
- An inbox key without the consumer name.
- An acknowledgement after a failed dead-letter write.
- A redrive that reuses the message ID of an earlier publish.
- A storage error that is retried forever because every storage error counts as an outage. One bad event then stops the consumer.
- A per-attempt timeout that requeues without a limit.
- A dead letter for a message that failed only because the database was down.
- An event named after a table or a command.

## Verification And Proof

- Parse [the event fixture](fixtures/README.md), then parse it again with one unknown property.
- Deliver the same event twice. Confirm one effect.
- Deliver one event to two consumers that share a database. Confirm that both apply it.
- Let the broker refuse one outbox row. Confirm that later rows are published.
- Slow the broker until a batch reaches its time limit. Confirm that the events already sent are not sent again.
- Fail the first attempt. Confirm that the second attempt applies the change.
- Let a redrive fail on its second message, then run it again at once. Confirm that every event arrives.
- Fail the dead-letter write. Confirm that the message is delivered again.
- Stop the database for longer than the retry schedule while messages arrive. Confirm no dead letters, and that every message is processed after the restart.
- Send one event that always causes a storage error while the database works. Confirm that it ends as `exhausted` and that later events are processed.
- Hang one attempt. Confirm that it ends as `exhausted` after five attempts.
