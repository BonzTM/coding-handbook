# Recipe: Add Event Publisher

Use this when another service must learn about a change. The rules are in [eventing-and-messaging.md](../services/eventing-and-messaging.md). Copy the code from [exampleworker](../reference/exampleworker/README.md).

## Files To Touch

- `contracts/events/<type>.schema.json`
- the payload type in `src/Orders.Core/Events/`
- the use case that causes the event
- `src/Orders.Infrastructure/Data/` — the `outbox_messages` table and a migration ([add-migration.md](add-migration.md))
- `src/Orders.Infrastructure/Messaging/` — the relay and the broker adapter, if the service has none
- both test projects

## Steps

1. Name the event after the fact, with the [type format](../../platform/events.md#envelope) of the platform.
2. Write the payload type from domain values, not from an entity or an HTTP type. State the [order rule](../../platform/events.md#ordering) in its description. Add it to the JSON context. Run the tests with `UPDATE_GOLDEN=1` to write the schema.
3. Build the `CloudEvent` in the use case. Use the entity ID as the subject, the tenant of the caller, and the active `traceparent`.
4. Add the outbox row to the same `SaveChangesAsync` as the change. When losing the event is acceptable, the specification must say so.
5. Register the relay. Add the gauges for waiting rows and their age.

## Invariants To Preserve

- The event and the change commit together, or not at all.
- Only the relay calls `IEventPublisher`.
- The event ID never changes between two attempts to publish.

## Proof

- A failed commit leaves no outbox row.
- A broker error leaves the row, and the next pass sends it in order.
- Two relays at the same time send each row once.
- `pwsh ./verify.ps1 -Integration`
