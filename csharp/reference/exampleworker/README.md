# exampleworker

An event worker with PostgreSQL and NATS JetStream. It consumes `orders.order.placed.v1`, stores one shipment for each order, and publishes `fulfillment.shipment.requested.v1`. It proves the guidance of [eventing-and-messaging.md](../../services/eventing-and-messaging.md) and the [event contract](../../../platform/events.md).

## Run It

```bash
docker compose up --build
curl -s localhost:8080/readyz
```

The integration tests publish real events. To publish one by hand, use the `nats` command-line tool with the body of [event.json](../../../platform/fixtures/event.json):

```bash
nats pub orders.order.placed.v1 "$(cat ../../../platform/fixtures/event.json)"
docker compose exec postgres psql -U owner -d worker -c 'select * from shipments'
```

Every other environment needs `ConnectionStrings__Default`, `Broker__Servers` and `Broker__CredentialsFile`. The worker does not start without them, or with an address that is not `tls://`. The platform team creates the stream. [appsettings.json](src/Orders.Worker/appsettings.json) documents every key.

## Redrive Dead Letters

WARNING: Repair the cause first. A message that still fails keeps its record.

1. Read the waiting records: `select queue, fingerprint, class, reason, attempts, created_at from dead_letters where redriven_at is null`.
2. Repair the cause.
3. Run the image with `--redrive invalid`, `--redrive permanent` or `--redrive exhausted`.

The command applies a received event in this worker only. Other consumers do not receive it again. An event that the broker refused (`queue` is `outbox`) goes to the broker. The command prints `queue` and `fingerprint` of each record that stayed, and returns 1. It stops early only when the database or the broker does not answer. A second run is safe.

## Verify It

```bash
pwsh ./verify.ps1                # offline
pwsh ./verify.ps1 -Integration   # with PostgreSQL and NATS containers; needs Docker
```

After an intended change of a payload, run the unit tests with `UPDATE_GOLDEN=1`. Review the diff in `contracts/events/`.

## Map

| Path | What it shows |
|---|---|
| `contracts/events/` | The payload schemas that this worker reads and writes |
| `src/Orders.Worker.Core/Events/` | The CloudEvents envelope and the payloads |
| `src/Orders.Worker.Core/Shipments/` | The use case, without broker or database types |
| `src/Orders.Worker.Infrastructure/Data/DeliveryStore.cs` | Attempts in the inbox row, with the consumer name in the key |
| `src/Orders.Worker.Infrastructure/Data/ShipmentStore.cs` | Inbox, change and outbox in one transaction |
| `src/Orders.Worker.Infrastructure/Messaging/DeliveryHandler.cs` | One attempt: apply, retry through the broker, dead-letter, or report an outage |
| `src/Orders.Worker.Infrastructure/Messaging/EventConsumerService.cs` | The read loop, which stops fetching during an outage |
| `src/Orders.Worker.Infrastructure/Messaging/OutboxRelay.cs` | One relay at a time, in order, with a limit for each pass and for refused rows |
| `src/Orders.Worker.Infrastructure/Messaging/NatsBroker.cs` | The only file that knows the broker |
| `src/Orders.Worker.Infrastructure/Telemetry/` | Lag, outbox age and dead-letter depth |
| `src/Orders.Worker/` | Host, probes, `--migrate`, and `--redrive` with its exit code |

## Limits

- `Broker:MaxInFlight` is 1, so all replicas together handle one event at a time and keep the order. A failing event therefore delays the next ones, for about two minutes at most. During an outage of the database, all of them wait. For more throughput, raise the value when order does not matter, or split the subject into partitions.
- The worker counts attempts in PostgreSQL before the work, not with the delivery counter of JetStream. That counter also rises when a message comes back after an outage. A message that kills the process therefore also stops after five attempts.
- An event that the broker refuses delays the events behind it for about 90 seconds, until it is a dead letter.
- Two services that write the same entity in parallel must lock its row first. Otherwise the outbox order can differ from the commit order.
