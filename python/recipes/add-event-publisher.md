# Recipe: Add Event Publisher

Use this when a state change must tell other services. [The event contract](../../platform/events.md) owns the envelope and names.

WARNING: The Python reference has no outbox or broker. The transaction and the polling loop exist. The relay and the publisher are yours to prove.

## Files To Touch

- `src/<app>/db/outbox.py`, `tables.py` and a migration
- the repository method that makes the change
- `src/<app>/workers/<broker>.py` for the publisher
- the event schema in `api/events/`, `platform-fixtures/event.json` and tests

## Steps

1. Name the event as a past-tense fact. Write its schema. Include the entity `version`, and state how a consumer keeps [the order](../../platform/events.md#ordering).
2. In the transaction of the change, lock the row of the entity, then insert the complete event into the outbox. The outbox order then matches the order of the changes. Store `traceparent`.
3. Write one relay pass. In one transaction: take `pg_try_advisory_xact_lock` and end the pass without it, read one batch of unsent rows in insert order, publish it with a timeout, mark it as sent, commit. Do not use `SKIP LOCKED`. Two relays could then publish a later event of a `subject` first. Keep the batch below the 10 seconds of `idle_in_transaction_session_timeout`.
4. Run the pass in [the polling worker](add-background-worker.md). A broker or database outage fails the pass, and the loop backs off and resumes. Do not mark a row as failed for an outage. If the broker answers but refuses one row five times, [move it to the dead letters](../../platform/events.md#publish) and alert. Otherwise it blocks every row behind it.
5. Delete sent rows after a retention time.
6. Record the age of the oldest unsent row as a metric. Alert on it.
7. Put `event_id`, `event_type` and `event_subject` into each log record about one event.

## Invariants To Preserve

- No publish happens in the transaction that changes state. Only the relay publishes inside a transaction, and no request waits for its lock.
- A crash can publish twice. It never loses an event.
- Core knows the fact, not the broker.
- The payload contains no secret, and only the personal data that consumers need.

## Proof

```bash
make test-integration
```

Prove a rollback without an event, a crash after the publish, two relays at once, the order of one `subject`, a refused row, a broker outage, and the shape of the shared fixture.
