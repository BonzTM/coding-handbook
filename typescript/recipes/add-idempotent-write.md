# Recipe: Add Idempotent Write

Use this for a `POST` that creates something or starts work. The [HTTP contract](../../platform/http-contract.md#idempotent-writes) owns the rules: key syntax, scope, lifetime, replay and conflicts.

## Files To Touch

- the header and body schemas under `src/api/`
- the use case and repository port under `src/core/`
- [idempotency.ts](../reference/exampleservice/src/db/idempotency.ts), copied to `src/db/`, and a migration for its table
- integration tests, the purge task in `src/index.ts`, and `api/openapi.yaml`

## Steps

1. Validate the `Idempotency-Key` header with a schema.
2. Hash the path, the query and the body with [fingerprint.ts](../reference/exampleservice/src/api/fingerprint.ts). With the body alone, the same key on `/orders/2/copies` returns the answer of `/orders/1/copies`. Two requests with the same key and different hashes are a conflict.
3. Begin a transaction. Take the advisory lock on tenant, subject, operation and key.
4. If the lock is taken, answer 409 with `Retry-After`.
5. Read the stored record. If it exists and is not expired, send its status and its text as they are, with `Idempotency-Replayed: true`. Do not parse the text with the current schema. A new required property would break the replay of an older record.
6. Do the write. Build the response from the result. Store the status and body in the same transaction.
7. Check the caller's signal, then commit.
8. Write the audit event only for a new result, not for a replay.
9. Delete expired records in batches with a background task.
10. Count each outcome: `new`, `replayed`, `in_progress` or `key_reused`. A replay has the status 201, so the HTTP metric cannot show a client that retries without end. See [instruments.ts](../reference/exampleservice/src/telemetry/instruments.ts).

```bash
npm test -- src/api
npm run test:integration
npm run verify
```

## Invariants To Preserve

- The lock, the write and the stored response share one transaction.
- Only a 2xx response is stored. After any other result, the same key works again.
- The stored body comes back byte for byte, even after the resource changed or was deleted.
- One caller never receives the response of another caller. A replay also needs a valid token and the role.
- The key and the body stay out of logs and metrics.

## Proof

- PostgreSQL tests cover the first request, a replay, a concurrent duplicate, a reused key, a failed write, a cancelled request and an expired record.
- A test proves that the hash changes with the path, the query and the body.
- An HTTP test replays after an update and after a delete, and replays a record that the current schema would refuse.
- `npm run verify` is green.
