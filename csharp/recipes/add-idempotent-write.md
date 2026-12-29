# Recipe: Add Idempotent Write

Use this for a `POST` that creates something or starts work. For an event, the inbox does the same job ([eventing-and-messaging.md](../services/eventing-and-messaging.md)). The [HTTP contract](../../platform/http-contract.md#idempotent-writes) defines the behavior. Copy the code from [exampleservice](../reference/exampleservice/README.md).

## Files To Touch

- `src/Orders.Api/Endpoints/<Resource>Endpoints.cs` — read the key and call the runner
- `src/Orders.Api/Idempotency/` — the key format, the fingerprint and the stored response
- `src/Orders.Core/Idempotency/` — the port `IIdempotencyRunner` and its results
- `src/Orders.Infrastructure/Data/Idempotency/` — the runner, the table and the retention job
- `src/Orders.Infrastructure/Data/Migrations/` — [add-migration.md](add-migration.md)
- `tests/Orders.IntegrationTests/` — the transaction can only be proven on PostgreSQL

## Steps

1. Read the `Idempotency-Key` header in the handler. Return `idempotency_key_invalid` when it does not match.
2. Build the scope from the caller, the operation name and the key.
3. Hash the values in the path and the query together with the bound body, as `IdempotencyKey.Fingerprint` does ([rule](../../platform/http-contract.md#idempotent-writes)). White space then does not change the fingerprint, and the body limit already applied.
4. Call the runner with the write as the operation. The runner does the following inside the execution strategy:
   1. Clear the change tracker. A retried attempt must not see entities of the failed one.
   2. Begin a transaction and take `pg_try_advisory_xact_lock` on the scope. If it returns false, return "in progress".
   3. Look for a stored record. If there is one, return a replay or "key reused".
   4. Run the operation. The repository uses the same scoped `DbContext`, so it joins the transaction.
   5. Store the response bytes and commit.
5. Write the metric and the audit record after the runner returns `Executed`.
6. Send the stored bytes for the first response too. A replay then cannot differ.

## Invariants To Preserve

- The claim, the write and the response share one transaction.
- A replay sends the stored bytes. Never build the response again from the current state, because it can have changed.
- The scope holds the tenant and the subject, so that no caller sees the response of another one.
- The lock and the primary key decide between two parallel requests. Application code cannot.
- A failed or cancelled operation stores nothing. The client can retry with the same key.
- The operation has no effect outside the transaction.
- No recovery job is necessary, because PostgreSQL releases the lock with the transaction.
- A retention job is necessary, because the records would grow forever. An expired record counts as absent before the job deletes it. A client that retries later than that repeats the effect, so the time must exceed its retry window.

## Proof

- Two requests at the same time: one effect, and one 409 with `Retry-After`.
- A lost connection before the commit, and one after it: one effect each.
- A cancelled request, then a retry with the same key: the retry succeeds.
- A request after the retention time, with `FakeTimeProvider`: a new effect.
- A missing key: 400.
- The same key with another body: 422. The same key of another user: a new effect.
- `pwsh ./verify.ps1 -Integration`
