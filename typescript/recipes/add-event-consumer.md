# Recipe: Add Event Consumer

Use this when a process handles a new event type. The [event contract](../../platform/events.md) owns the envelope, retries and dead letters. [Eventing](../services/eventing-and-messaging.md) explains the implementation.

## Files To Touch

- the type and payload schema in `src/messaging/cloud-event.ts`
- the domain event in `src/core/events.ts`, and its handler
- the migration of the inbox and attempt tables, with the consumer name in both keys, if the database has none
- tests, alert and runbook

## Steps

1. Find the payload schema that the producer published. Do not guess it from a sample.
2. Parse with `z.object`, and each enum with `tolerantEnum`. Map the event to a domain event.
3. Write only through the repository that `process` receives. It belongs to the inbox transaction. For a new table, add it to [the projection](../reference/exampleworker/src/db/postgres-projection.ts).
4. Compare the entity `version` with the stored one. Ignore an event that is not newer.
5. Throw `PermanentError` only when a domain rule rejects the event.
6. Add an alert for dead letters, and add the inspection, the repair and `node dist/redrive.js <limit>` to the runbook.

```bash
npm test -- src/messaging
npm run test:integration
npm run verify
```

## Invariants To Preserve

- Two deliveries of one event cause one effect. Two consumers in one database both get it.
- The acknowledgement comes after the commit or the stored dead letter.
- Shutdown returns unfinished work without the use of an attempt.
- A replay keeps the event ID. Trace context never authorizes anything.

## Proof

- Tests cover a duplicate, a lost acknowledgement, a late event, an unknown property, a retry that succeeds, exhaustion, a hung attempt, a failed dead-letter write and an outage longer than the retry schedule.
- The integration suite covers the real broker and database.
- A redrive applies the event once, and another consumer does not get a second effect.
- `npm run verify` is green.
