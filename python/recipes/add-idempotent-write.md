# Recipe: Add Idempotent Write

Use this for every `POST` that creates something or starts work. [The HTTP contract](../../platform/http-contract.md#idempotent-writes) owns the semantics. The reference has the mechanism, so a new write reuses it.

## Files To Touch

- the router, which builds an `IdempotencyClaim`
- the use case and the repository method
- unit and integration tests

## Steps

1. Take the key with the `IdempotencyKey` type.
2. Build the claim with `build_claim(request, operation, key, caller, command)` and a new `operation` name. It [hashes the path values and the query with the body](../../platform/http-contract.md#idempotent-writes). With the body alone, one key on `/orders/2/copies` returns the answer of `/orders/1/copies`.
3. In the use case, authorize, then call `find_recorded(claim)` and return a hit before any other work.
4. Call other services before the transaction. Never call them inside it.
5. In the repository, use one `transaction()` and this order:
   1. `idempotency.lock_claim`
   2. `idempotency.find_recorded`, because another request can finish between the first check and the lock
   3. the change
   4. `idempotency.store` with the rendered success response
6. Return the stored bytes. Add `Idempotency-Replayed: true` to a replay.

## Invariants To Preserve

- The claim, the change and the response commit together.
- Only a success is stored.
- The scope contains tenant and subject.

## Proof

```bash
uv run pytest tests/unit/api/http -k replay
make test-integration
```

On PostgreSQL, prove a replay, a different path value, query and body, a claim in progress, concurrent requests, a rollback, a cancellation and expiry. Copy [`test_orders.py`](../reference/exampleservice/tests/integration/test_orders.py).
