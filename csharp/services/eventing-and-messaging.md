# Eventing and Messaging

How a C# service consumes and publishes events. The envelope, the retry schedule and the dead-letter classes belong to the [event contract](../../platform/events.md). [exampleworker](../reference/exampleworker/README.md) is the compiled version of every rule here.

## Default Approach

- Keep the broker behind two small ports in Core: `IMessageSource` and `IEventPublisher`. One adapter in Infrastructure knows the client library.
- Use NATS JetStream when the specification names no broker. Record the choice in an ADR.
- Use no message framework by default. A framework that owns the topology, the format and the retries needs an ADR. Check its license too: MassTransit 9 is a [commercial release](https://masstransit.massient.com/introduction/v9-announcement).
- Store the inbox, the outbox and the dead letters in the database of the service.

### Contract Source And Envelope

`CloudEvent` holds the attributes. `CloudEvent.Parse` rejects an incomplete envelope and ignores unknown members. Put the schema of each payload in `contracts/events/`. A test compares it with the type.

### Consumer Rules

```csharp
db.InboxMessages.Add(new InboxMessage { Source = received.Source, EventId = received.Id, ProcessedAt = now });
db.Shipments.Add(shipment);
db.OutboxMessages.Add(outgoing);
await db.SaveChangesAsync(cancellationToken); // one transaction
```

- Store the inbox entry, the change and the outgoing event in one `SaveChangesAsync`. A unique violation on the inbox is a duplicate.
- After a unique violation, read the inbox again. If the event is there, it is a duplicate. If not, a domain rule failed.
- Give each delivery its own DI scope and an attempt timeout.
- Give the handler no shutdown token. The attempt timeout bounds it, so a stopping worker finishes the event that it holds.
- Take one message at a time from the broker. A worker that buffers messages uses up their attempts when it stops.
- Restart the read loop after a broker error. A loop that ended looks healthy from outside.

### Ordering And Concurrency

JetStream redelivers a message after its delay, and other messages can overtake it. `MaxAckPending = 1` keeps the order of the consumer over all replicas. It also limits the throughput to one event at a time. Raise it when order does not matter. When it does, split the subject into partitions.

### Retries And Dead-Letter Behavior

- Ask the broker for the next attempt with a delay. `RetryPolicy` holds the schedule.
- Let the broker count the attempts, and let the handler end them. Set `MaxDeliver` to unlimited, because JetStream otherwise stops without a dead letter.
- Set `AckWait` above the attempt timeout plus the settlement.
- Store the complete body, the class, the reason and the attempts.
- When the dead-letter write fails, ask for redelivery.
- Ship a redrive command. Apply the stored event in this service only, because the other consumers already have it.

### Outbox And Relay

- Write the outbox row in the transaction of the change. Never publish from a request handler.
- Let one relay run at a time. `OutboxRelay` holds an advisory lock for each pass.

WARNING: `FOR UPDATE SKIP LOCKED` prevents a double claim, but it does not keep the order. Two relays can publish two events of one entity in the wrong order.

- Stop the pass at the first failure. Mark the rows that were sent.
- Send the event ID as `Nats-Msg-Id`. The broker then drops a quick duplicate.
- Two transactions that change the same entity must lock its row first. The outbox order is then the commit order.

### Retention

Delete sent outbox rows and old inbox rows on a schedule. Keep the inbox longer than the stream keeps messages. Never delete a waiting row or a dead letter automatically.

### Observability

- Continue the trace of `traceparent` in a consumer span. Put the active span into each outgoing event.
- Measure the messages that wait, the age of the oldest outbox row, the dead letters and the duration for each outcome.
- Alert on the outbox age and on the dead letters.
- Never use an event ID, a subject or a tenant as a metric attribute.

## Common Mistakes And Forbidden Patterns

- An acknowledgement before the commit.
- An inbox entry in its own transaction.
- `Task.Delay` between two attempts while the message stays unsettled.
- An in-memory broker or store outside tests.
- An anonymous broker connection outside Development and Test.
- A strict parser that rejects an added property.

## Verification And Proof

- Parse the [event fixture](../../platform/fixtures/README.md), also with an unknown member.
- Test each settlement with a fake delivery and `FakeTimeProvider`: applied, duplicate, invalid, rejected, failed, timed out, and a dead-letter store that fails.
- Test on PostgreSQL: parallel duplicates, a lost commit, and two relays at the same time.
- Test on the real broker: delayed redelivery with the next attempt number, and the complete path.
- Stop the worker during an event. The event completes, and the next one stays in the broker.
- Run `pwsh ./verify.ps1 -Integration`.
