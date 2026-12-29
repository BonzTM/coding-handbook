# Recipe: Add Event Consumer

Use this to turn events of another service into a durable change. The rules are in [eventing-and-messaging.md](../services/eventing-and-messaging.md). Copy the code from [exampleworker](../reference/exampleworker/README.md).

## Files To Touch

- `contracts/events/<type>.schema.json`
- `src/Orders.Worker.Core/Events/` — the payload type and its validation
- `src/Orders.Worker.Core/<Domain>/` — the use case and its store port
- `src/Orders.Worker.Infrastructure/Data/` — the store and a migration ([add-migration.md](add-migration.md))
- `src/Orders.Worker.Infrastructure/Messaging/NatsBroker.cs` — the filter subject
- both test projects

## Steps

1. Take the payload schema from the producer. Write the payload type and its `Parse` method.
2. Write the use case. Throw `InvalidEventException` for a broken payload and `RejectedEventException` for a domain rule. Every other exception is retried.
3. Write the store with one transaction: mark the inbox row, store the change, store the outgoing events. Copy `ShipmentStore`.
4. Read the order rule in the schema. Keep `Broker:MaxInFlight` at 1, or apply only a newer `version`.
5. Add the event type to the filter of the consumer. For a second type, select the use case by `CloudEvent.Type`. An unknown type is `invalid`.
6. Write down in the runbook who repairs a dead letter, and how to redrive it.

## Invariants To Preserve

- A second delivery changes nothing.
- An acknowledgement follows a commit or a stored dead letter.
- Core knows no broker type.

## Proof

- The same event twice, also in parallel: one effect.
- An invalid event: one dead letter and no retry.
- A failed first attempt: the second one applies the change.
- An event that the database always refuses: `exhausted` after five attempts, and the next event is applied.
- The metrics and the log show the retry and the dead letter.
- `pwsh ./verify.ps1 -Integration`
