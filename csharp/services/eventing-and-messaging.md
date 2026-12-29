# Eventing and Messaging

How a C# service consumes and publishes events. The envelope, the retry schedule, the outage rule and the dead-letter classes belong to the [event contract](../../platform/events.md). [exampleworker](../reference/exampleworker/README.md) is the compiled version of this page.

## Default Approach

- Keep the broker behind two small ports in Core: `IMessageSource` and `IEventPublisher`. One adapter in Infrastructure knows the client library.
- Use NATS JetStream when the specification names no broker. Record the choice in an ADR.
- Use no message framework by default. A framework that owns the topology, the format and the retries needs an ADR. Check its license too: MassTransit 9 is a [commercial release](https://masstransit.massient.com/introduction/v9-announcement).
- Expect at least one delivery, never exactly one. Make the consumer idempotent before you add retries.
- Store the inbox, the outbox and the dead letters in the database of the service.

### Contract Source And Envelope

- `CloudEvent` holds the attributes. `CloudEvent.Parse` rejects an incomplete envelope and ignores unknown members.
- Reject control characters in the attributes. PostgreSQL refuses NUL, so every write for that event would fail, which looks like an outage.
- Put the schema of each payload in `contracts/events/`. A test writes it from the type and compares both. Its description states the [order rule](../../platform/events.md#ordering).
- Add a property to extend an event. Never change the meaning of one. A breaking change is a new type with the next major number.

### Consumer Rules

`DeliveryHandler` does these steps for each delivery:

1. Parse. A broken message or an unknown event type is a dead letter (`invalid`) at once. An event that the consumer skips is lost without a trace.
2. Count the attempt in the inbox row, in its own short transaction. The answer also shows a duplicate and a message that used all attempts.
3. Begin a transaction. Mark the inbox row as processed. If it already is, stop: another replica was faster. The key of the row is the consumer name, `source` and `id`. Without the name, a second consumer in the same database would lose the event.
4. Store the change and the outgoing events. Commit.
5. Acknowledge.

- Give each delivery its own DI scope and an attempt timeout.
- Give the handler no shutdown token. Its timeouts bound it, so a stopping worker finishes the event that it holds.
- Take only as many messages from the broker as the worker handles at once. `NatsBroker` takes one. A message that waits in the process loses its acknowledgement time, and a stopping worker still holds it.
- Restart the read loop after a broker error. A loop that ended looks healthy from outside.
- Fail readiness while the worker cannot receive. A connection that answers a ping is not enough.

WARNING: `NextAsync` returns nothing when the consumer was deleted, as if no message waits. After each empty pull, `NatsBroker` calls `RefreshAsync`, which fails. The loop then creates the consumer again.

### Ordering And Concurrency

JetStream redelivers a message after its delay, and other messages can overtake it. `MaxAckPending = 1` holds all later events until the failed one is settled, over all replicas. It also limits the throughput to one event at a time.

- Raise it only when the events carry the entity `version` and the consumer applies only a newer one, or when order does not matter.
- For more throughput with order, split the subject into partitions with one consumer each.
- Do not start parallel work for two events of one subject.

### Retries, Outages And Dead Letters

- Count attempts in PostgreSQL. The delivery counter of JetStream also rises when a message comes back after an outage.
- Ask the broker for the next attempt with a delay. `RetryPolicy` holds the schedule.
- After a failed attempt, call `IsAvailableAsync` once. If it fails, it is an outage. The exception alone cannot tell: a timeout can come from this event or from a database that is gone.
- In an outage, return the message, fail readiness and stop fetching. `EventConsumerService` checks with growing waits, takes the count back, and continues.
- Set `MaxDeliver` to unlimited. JetStream would otherwise drop the message without a dead letter.
- A failed acknowledgement or return is no outage. The result is durable, and the broker delivers the message again. Count it, because a redelivery loop shows nowhere else.
- Set `AckWait` above the attempt timeout plus the settlement.
- Store the complete body, the class, the reason and the attempts.
- Ship a redrive command. An operator starts it. Never redrive in a loop. `DeadLetterRedriver` follows the [redrive rules](../../platform/events.md#retry-and-dead-letters):
  - A received event is applied in this service only, because the other consumers already have it. The effect and the mark share a transaction. Only the inbox row of this consumer changes.
  - An event that the broker refused is published directly, with the same event ID and a new message ID. The outbox would hide a second refusal from the operator. The mark follows the answer of the broker.
  - A letter that still fails stays, and the next one follows. The run stops only when the database or the broker does not answer.
  - The command names each letter that stayed and returns 1, so a Job cannot hide it.
- Write into the runbook what lands there, who gets the alert, and how the redrive works.

### Broker Connection

Outside Development and Test, `BrokerOptionsValidator` stops the start without a credentials file, with an address that is not `tls://`, or with a user in the address ([reason](../../platform/security.md#secure-start)). With `nats://`, the client continues in plaintext when the server offers no TLS. The message of the validator does not repeat the address.

### Outbox And Relay

- Write the outbox row in the transaction of the change. Never publish from a request handler: the commit or the publish can fail alone.
- Let one relay run at a time. `OutboxRelay` holds an advisory lock for each pass and publishes inside that transaction. This is the only allowed network call in a transaction: no request waits for its lock, and the pass has a limit. After 5 seconds, no other publish starts. The limit must not cancel the commit, or a slow broker gets the same events again in every pass. The relay raises `idle_in_transaction_session_timeout` for this transaction. A shorter limit would end the session during a publish, and PostgreSQL would undo the marks.

WARNING: `FOR UPDATE SKIP LOCKED` prevents a double claim, but it does not keep the order. Two relays can publish two events of one entity in the wrong order.

- Stop the pass at the first failure. Mark the rows that were sent.
- When the broker answers and refuses a row, count it. After five refusals, move the row to the dead letters. It would otherwise block every row behind it. `NatsBroker` throws `EventRefusedException` for that, for example for an event over the size limit. A broker that does not answer, or that has no space, counts nothing.
- A crash after the publish sends the row again. The inbox of the consumer handles that, so the relay needs no more logic.
- Send the event ID as `Nats-Msg-Id`. The broker then drops a quick duplicate.
- Two transactions that change the same entity must lock its row first. The outbox order is then the commit order.

### Retention

Delete sent outbox rows and old inbox rows on a schedule. Keep the inbox longer than the stream keeps messages. Never delete a waiting row or a dead letter automatically.

### Observability

- Continue the trace of `traceparent` in a consumer span. Put the active span into each outgoing event.
- `WorkerMetrics` emits the [metrics of a consumer](../../platform/operations.md#metrics), the outbox age and the outage state. The age rises also while no measurement succeeds.
- `outcome` separates applied events, duplicates, retries, dead letters and outages. `orders.event.unsettled` counts failed acknowledgements.
- Alert on an outage, on the age of the oldest event, on the outbox age and on dead letters. The age is the first sign that a consumer falls behind.
- Log each retry, dead letter and outage once, with [the ID, the type and the subject](../../platform/operations.md#logs) of the event. The consumer span covers the settlement too, so these records have a trace.
- Never use an event ID, a subject or a tenant as a metric attribute.

## Common Mistakes And Forbidden Patterns

- An acknowledgement before the commit.
- `Task.Delay` between two attempts while the message stays unsettled.
- An in-memory broker or store outside tests.
- An anonymous or plaintext broker connection outside Development and Test.
- Every storage error treated as an outage. One bad event then stops the consumer forever.
- A broker type in Core.
- An event schema that exists only in code.

## Verification And Proof

- Parse the [event fixture](../../platform/fixtures/README.md), also with an unknown member.
- Test each result with a fake delivery and `FakeTimeProvider`: applied, duplicate, invalid, rejected, failed, timed out, and an event whose process died five times.
- Keep the store down for longer than the retry schedule while events arrive. Confirm no dead letter, one fetched message, and every event processed afterwards.
- On PostgreSQL: parallel duplicates, a lost commit, two consumers in one database, two relays at the same time, a row that the broker refuses, a broker that is slower than the limit of a pass, and an event that a constraint always refuses. That one ends as `exhausted`, and the next one is applied.
- Let the second letter of a redrive fail, then run it again at once. Confirm that every event arrives.
- Run the real command with three letters, of which the broker refuses the first ([RedriveCommandTests](../reference/exampleworker/tests/Orders.Worker.IntegrationTests/RedriveCommandTests.cs)). Confirm that the others arrive, the name of the first, and the exit code.
- On the real broker: delayed redelivery before any other event, a deleted consumer that makes the worker not ready, and the complete path.
- Stop the worker during an event. The event completes, and the next one stays in the broker.
- Run `pwsh ./verify.ps1 -Integration`.
