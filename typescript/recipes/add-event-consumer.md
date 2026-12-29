# Recipe: Add Event Consumer

Use this when a process handles a new event type. The [event contract](../../platform/events.md) owns the envelope, retries and dead letters.

## Files To Touch

- the type and payload schema in `src/messaging/cloud-event.ts`
- the domain event in `src/core/events.ts`, and its handler
- the inbox table migration, if the consumer writes to PostgreSQL
- tests, alert and runbook

## Steps

1. Find the payload schema that the producer published. Do not guess it from a sample.
2. Parse with `z.object`. Map the event to a domain event.
3. Apply the change in the inbox transaction.
4. Compare the entity `version` with the stored one. Ignore an event that is not newer.
5. Throw `PermanentError` only when a domain rule rejects the event.
6. Add an alert for dead letters and a redrive command to the runbook.

```bash
npm test -- src/messaging
npm run verify
```

## Invariants To Preserve

- Two deliveries of one event cause one effect.
- The acknowledgement comes after the commit or the stored dead letter.
- Shutdown returns unfinished work without the use of an attempt.
- Trace context never authorizes anything.

## Proof

- Tests cover a duplicate, a late event, an unknown property, a retry that succeeds, exhaustion, a hung attempt, a failed dead-letter write and an outage longer than the retry schedule.
- The integration suite covers the real broker and database.
- `npm run verify` is green.
