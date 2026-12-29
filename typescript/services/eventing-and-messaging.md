# Eventing And Messaging

How to publish and consume events that meet the [event contract](../../platform/events.md).

## Default Approach

The platform contract owns the envelope, names, delivery order, retry limits, dead-letter classes and the default broker. This page owns the TypeScript implementation. [exampleworker](../reference/exampleworker/) is the worked example. Its stores use PostgreSQL when `DATABASE_URL` is set. Its broker is in memory, so replace it before you deploy.

### Envelope

- An event is a fact in the past tense. A command asks for an action. It has its own contract.
- Parse with `z.object`. It drops unknown members, so an added attribute is safe. Never use `z.strictObject` for an event. Read an enum with [tolerantEnum](../foundations/serialization.md#unknown-enum-values).
- Check the byte size before `JSON.parse`. Broker metadata and a generic type prove nothing about the message.
- Subscribe only to the types that you handle. An unknown `type` is `invalid`. Do not skip it.
- Map the envelope and payload to a domain event. Core code never sees CloudEvents names.

### Publish

- A publish after the commit can lose the event. A publish before it can announce a change that rolls back. The outbox prevents both. Publish directly only when the loss is acceptable, and document that.
- In the transaction of the state change, lock the row of the entity, then insert the outbox row. Sort the outbox by a sequence, not by time.
- One relay works at a time, under `pg_try_advisory_xact_lock`. It publishes in order inside its transaction, and starts no new publish after ten seconds. Neither this limit nor the shutdown cancels the commit.
- Copy the relay in [outbox.ts](../reference/exampleworker/src/messaging/outbox.ts) and its store in [postgres-outbox.ts](../reference/exampleworker/src/db/postgres-outbox.ts). The store starts with `SET LOCAL idle_in_transaction_session_timeout = '15s'`. The limit in [pool.ts](../reference/exampleworker/src/db/pool.ts) is shorter than one slow publish, and PostgreSQL would then undo the marks and the counts.
- Publish first, then mark the row as sent. A crash between the two causes a duplicate, which the inbox removes.
- After a failed publish, ask the broker for its state. A broker that is down or accepts nothing is an outage and costs no attempt. A refusal by a broker that answers counts. After five, move the row to the dead letters.
- Do not hide the delivery rules behind a general broker interface.

### Consume

Copy [consumer.ts](../reference/exampleworker/src/messaging/consumer.ts) and the files beside it.

- Copy [postgres-inbox.ts](../reference/exampleworker/src/db/postgres-inbox.ts). The effect gets a projection that holds the client of the inbox transaction. A handler that writes through any other connection commits apart from the mark.
- The adapter for a real broker needs TLS outside development. Refuse a plaintext address and credentials in the address, as the [security contract](../../platform/security.md#service-to-service) says.
- Set the prefetch or the maximum of unacknowledged messages of the broker client to the concurrency of the consumer. See the [event contract](../../platform/events.md#consume).
- Give the consumer two signals. One stops intake. The other cancels attempts, and only after the in-flight budget ends.
- Race each attempt against its time limit. A handler that ignores its signal must not hold a slot forever.
- The inbox key is the consumer name, `source` and `id`. Keep the name in a constant. A new name applies every old event again.
- Count an attempt in the database before the work. Do not count an event that is already applied. Its acknowledgement can fail many times, and it must not become a dead letter. After a failure, check the database once. Then decide between an outage and a failed message.
- Treat only a domain rejection as permanent. Retry every other error.
- In an outage, end the subscription, return the messages, and turn readiness off. Take the counts back after the recovery.
- Run the events of one subject one after another. [lanes.ts](../reference/exampleworker/src/messaging/lanes.ts) does this inside one process. More replicas need a partition by subject in the broker.
- Compare the entity `version` with the stored one. Ignore an event that is not newer.

### Inbox, Dead Letters And Replay

- Keep inbox rows longer than any redelivery or replay can take. An early removal applies an event twice.
- A dead letter needs an alert, an owner, a repair and an age limit.
- Redrive with [redrive.ts](../reference/exampleworker/src/db/redrive.ts). It moves one letter in each transaction into the outbox, oldest first, with a new broker message ID and the same event ID, and resets only the attempts of its own consumer. It leaves a letter that it cannot read.
- A replay keeps the original event ID and time, is rate-limited, and passes the current schema and authorization. Prove on a small batch that it has no second effect.

### Telemetry

- Give each delivery a child logger with `event_id`, `event_type` and `event_subject`. Every record about the event then has them, also for an event with an unknown type.
- Start a consumer span for each attempt. Continue the trace from the `traceparent` attribute. It proves no identity.
- Record `messaging.process.duration`, a counter with the outcome, and the age of the oldest message. Outcomes are a closed set. They include duplicates, failed acknowledgements, retries, outages and each dead-letter class. Also measure the outbox backlog and count refused rows.

## Common Mistakes And Forbidden Patterns

- A strict event parser.
- An inbox row in a different transaction from the effect.
- An acknowledgement after a failed dead-letter write.
- An unknown error that goes to the dead-letter store on the first attempt.
- A total delivery limit that stops a healthy consumer.
- An event ID or tenant as a metric attribute.
- `SKIP LOCKED` in the relay. A second relay can then publish a later event of a subject first.

## Verification And Proof

- Run the tests that the [event contract](../../platform/events.md#verification-and-proof) lists. Use fake timers for the waits.
- Prove the concurrency maximum with a controlled promise.
- Test the stores against PostgreSQL: an effect that fails, two deliveries at the same time, a publish slower than the pool allows, a batch that reaches its limit, a refused row, and two relays. See [stores.integration.test.ts](../reference/exampleworker/src/integration/stores.integration.test.ts).
- Test the redrive: a failure on the second message, another consumer in the same database, and a broker that drops a known message ID.
- Test the real broker adapter against a real broker in the integration suite.

Related: [database](database.md), [resilience](../operations/resilience.md), and [contracts](../foundations/contracts-and-compatibility.md).
