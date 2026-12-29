# Recipe: Add Idempotent Write

Use this when a client may repeat a request that creates or charges something. A client that times out cannot know whether the first request worked.

## Files To Touch

- `crates/service/migrations/` for the key table, once per service
- `crates/core/src/` for the command fingerprint and the outcome type
- `crates/service/src/db/` for the transaction
- `crates/service/src/http/` for the header and the replay response
- `crates/service/tests/it/postgres.rs`

## How It Works

The key and the business write commit in one transaction:

1. Insert the key with a fingerprint of the request. The primary key is `(tenant_id, key)`.
2. If the insert succeeds, perform the write and commit both.
3. If the key exists, read the stored result. Return it when the fingerprint matches. Report misuse when it does not.

A second request with the same key waits at step 1 until the first one commits. PostgreSQL does the waiting, so the design needs no "in progress" state, no lease, and no cleanup after a crash. `lock_timeout` limits the wait and leads to 409.

## Steps

1. Require the `Idempotency-Key` header. Return 400 without it. Limit its length and characters.
2. Compute the fingerprint from the parsed command, not from the body text.
3. Give the store one method that takes the write, the key, the fingerprint, and the expiry together.
4. Insert the key first, with `ON CONFLICT ... DO UPDATE ... WHERE expires_at <= now`. Zero affected rows means that a live key exists.
5. Return the stored result with the original status and an `Idempotency-Replayed: true` header.
6. Delete expired keys in the background.

If the created resource can change later, store a copy of the original result with the key. The reference joins to the widget, because widgets never change.

## Invariants

- The key and the write commit together or not at all.
- A failed write leaves the key unused.
- Keys belong to a tenant.
- The same key with different input is an error, never a replay.
- Calls to other systems do not happen inside the transaction. Send them through the outbox.

## Proof

- `concurrent_retries_insert_one_widget`: eight parallel requests create one row.
- `failed_create_does_not_consume_its_key`: the key is free after a conflict.
- `a_locked_key_reports_in_progress`: a blocked key returns 409 within the lock timeout.
- `retry_replays_the_same_bytes`: the replayed body is identical.
- `make verify` and `make test-db`

Example: [`db/widgets.rs`](../reference/exampleservice/crates/service/src/db/widgets.rs) and [`postgres.rs`](../reference/exampleservice/crates/service/tests/it/postgres.rs).
