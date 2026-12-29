# Recipe: Add Event Publisher

Use this when other services must learn a fact reliably. Rules: the [event contract](../../platform/events.md) and [eventing](../services/eventing-and-messaging.md#publish). The relay of [exampleworker](../reference/exampleworker/src/messaging/outbox.ts) is the example.

## Files To Touch

- the payload schema in `contracts/events/`
- the port in `src/core/`
- the outbox table: migration, SQL and row schema in `src/db/`
- the relay, its lifecycle in `src/index.ts`, tests and runbook

## Steps

1. Name the type as the [event contract](../../platform/events.md#envelope) says. Put the entity `version` in `data`. Commit the payload schema.
2. Build the event through the schema. Set a maximum size.
3. Write the change and the outbox row in one transaction. If you publish directly, document the loss that you accept.
4. Claim rows in batches with `FOR UPDATE SKIP LOCKED` and a lease.
5. Publish with the stored event ID. Then mark the row.
6. Bound the concurrency, the timeout, the retries and the drain of the relay.
7. Measure the backlog, the oldest age, the attempts, the result and the publish time.

```bash
npm test -- src/messaging
npm run test:integration
npm run verify
```

## Invariants To Preserve

- Core imports no broker client and no envelope type.
- The event ID is the same after every retry and replay.
- No payload and no ID becomes a metric attribute.

## Proof

- Fixtures prove the current and each supported version.
- Integration tests cover commit, rollback, a crash before the mark, a duplicate publish and an expired lease.
- A test with the real broker proves acknowledgement and redelivery.
- The relay clears a backlog and stops inside its budget.
- `npm run verify` is green.
