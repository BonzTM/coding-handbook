# Recipe: Add Event Consumer

Use this when a message changes state. [The event contract](../../platform/events.md) owns the envelope, the retry schedule and the dead-letter classes.

WARNING: The Python reference has no consumer, inbox or broker. Nothing here is proven code. Write the integration test with the real broker first.

## Files To Touch

- `src/<app>/workers/<broker>.py` for the broker loop and settlement, with the metrics that [platform](../../platform/operations.md#metrics) lists
- a tolerant envelope and payload model beside it
- the use case, and `src/<app>/db/inbox.py` with a migration
- `platform-fixtures/event.json` and tests

## Steps

1. Parse the envelope with a tolerant model. Reject with class `invalid` when it does not parse, or when its `type` is unknown.
2. In one `transaction()`: insert the consumer name, `source` and `id` into the inbox, then apply the change. If the row exists, commit and acknowledge.
3. Take the tenant from `tenantid`.
4. Before the work, count the attempt in a short transaction. If this write fails, it is an outage. Give each attempt [the shared timeout](../../platform/events.md#retry-and-dead-letters).
5. Use the delayed redelivery of the broker for a retry. Do not sleep.
6. When a shutdown cancels an attempt, take the count back before the pool closes. After a failed attempt, call `ping()` once. If it fails, take the count back, stop fetching, return the held messages and report not ready. Check again with waits up to 60 seconds, then resume. Do not decide by the exception class.
7. Write the dead letter before you acknowledge.
8. Run a fixed number of consumers, with one message of a `subject` at a time. Apply an event only when its `version` is newer, or hold later events. The event schema states which.
9. Set the `source` context variable to the `source` of the event, for the audit records.
10. Put `event_id`, `event_type` and `event_subject` into each log record about the event, also for a retry and a dead letter.
11. Continue the trace from `traceparent`.

## Invariants To Preserve

- One bad message never ends the consumer.
- An outage creates no dead letter.
- The acknowledgement follows the commit.
- A stop takes no new message and finishes the current ones inside the budget.

## Proof

```bash
make test-integration
```

Stop the database for longer than the retry schedule while messages arrive. Prove that there is no dead letter and that every message is processed later. Send one event that always causes a storage error. Prove that it ends as `exhausted` and that later events are processed. Also prove a duplicate, one event for two consumers in one database, a retry, exhaustion, a failed dead-letter write, a redrive that fails on its second message, a hung attempt, a stop during work, and the shared fixture with one added field.
