# Recipe: Add Idempotent Write

Use this when a client must be able to repeat a write without a second effect. The behavior of the header is in the [HTTP contract](../../platform/http-contract.md#idempotent-writes). Example: `Execute` in [postgres.go](../reference/exampleservice/internal/db/postgres.go).

For events, use the inbox of [add-event-consumer.md](add-event-consumer.md).

## Files To Touch

- `internal/core/`: the use case takes a `Writer`, the transaction of the caller
- `internal/db/`: the new statement of the `Writer`, and the table `idempotency_keys`
- `internal/api/http/`: the route through `s.idempotent`
- `api/openapi.yaml`: the header and the statuses 400, 409 and 422

## Steps

1. Write the use case against `core.Writer`. It must not open its own transaction.
2. Register the route with a stable operation name: `s.idempotent("orders.create", s.createOrder)`. The name is part of the key. Do not change it later.
3. The store then does this in one transaction:
   1. Take an advisory lock for tenant, caller, operation and key. If another request holds it, answer 409.
   2. If a response is stored, compare the hash of the request. `requestHash` covers the path, the query and the body. Return the response, or 422 for another request.
   3. Run the change.
   4. Store the response.
   5. Commit.
4. Schedule `PurgeExpired`.

## Invariants

- The change and the stored response commit together. A crash, a timeout or a lost connection rolls back both, so the client can retry with the same key.
- Only a 2xx is stored. A stored 500 would repeat an outage for a day.
- **The change does nothing outside the transaction.** For a call to another system, write an event to the outbox in the change, and pass the key on in the later call.
- A key has a [limited life](../../platform/http-contract.md#idempotent-writes). Write the limit in the API document.
- The store is the database. A store in memory fails with the second instance.

## Proof

Run these against a real database:

- the same request twice: one row, equal bodies
- two equal requests at the same time: one 201 and one 409
- a failed change, then a retry: 201
- a client that disconnects, then a retry: 201
- the same key with another body, another path value and another query value: 422 each. With a hash of the body alone, `/orders/2/copies` gets the stored answer of `/orders/1/copies`. See [idempotent_internal_test.go](../reference/exampleservice/internal/api/http/idempotent_internal_test.go).
- the same key from two instances: one row
- a key older than the limit: the write runs again
