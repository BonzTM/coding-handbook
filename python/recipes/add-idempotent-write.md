# Recipe: Add Idempotent Write

Use this for every `POST` that creates something or starts work. [The HTTP contract](../../platform/http-contract.md#idempotent-writes) owns the semantics. The reference has the mechanism, so a new write reuses it.

## Files To Touch

- the router, which builds an `IdempotencyClaim`
- the use case and the repository method
- unit and integration tests

## Steps

1. Take the key with the `IdempotencyKey` type.
2. Build the claim with a new `operation` name and a hash of the parsed command.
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

On PostgreSQL, prove a replay, a different body, a claim in progress, concurrent requests, a rollback, a cancellation and expiry. Copy [`test_orders.py`](../reference/exampleservice/tests/integration/test_orders.py).
