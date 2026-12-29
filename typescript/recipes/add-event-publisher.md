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
3. In one transaction, lock the row of the entity, write the change and insert the outbox row. If you publish directly, document the loss that you accept.
4. Copy [postgres-outbox.ts](../reference/exampleworker/src/db/postgres-outbox.ts), its migration and the relay. Call `addToOutbox` with the client of the transaction.
5. Publish with the stored message ID, so that the broker can drop a duplicate. For a new event, it equals the event ID. Then mark the row.
6. Bound the time of a publish and of a batch. Stop the relay with the intake signal.
7. Alert on a row that the broker refused five times.
8. Measure the backlog, the oldest age, the attempts, the result and the publish time.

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
- Integration tests cover commit, rollback, a crash before the mark, a duplicate publish, a refused row and two relays.
- A test with the real broker proves acknowledgement and redelivery.
- The relay clears a backlog and stops inside its budget.
- `npm run verify` is green.
