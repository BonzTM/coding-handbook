# Recipe: Add Idempotent Write

Use this when a client may repeat a request that creates or charges something. A client that times out cannot know whether the first request worked. The [HTTP contract](../../platform/http-contract.md#idempotent-writes) has the rules.

## Files To Touch

- `crates/service/migrations/` for the key table, once per service
- `crates/core/src/idempotency.rs` for the fingerprint of the command
- `crates/core/src/service.rs` for the scope and the reply
- `crates/service/src/db/` for the transaction
- `crates/service/src/http/` for the header and the replay
- `crates/service/tests/it/postgres.rs`

## Steps

1. Require the `Idempotency-Key` header before you read the body.
2. Compute the fingerprint from the parsed command, with every value of the path and the query that the operation uses. Do not hash the body text, because a retry can have other spaces.
3. Give the store one method that takes the write, the scope, the fingerprint, the encoded reply, and the expiry.
4. In one transaction:
   1. Take `pg_try_advisory_xact_lock` on the scope. Without it, return "in progress".
   2. Read a reply that has not expired. Return it when the fingerprint matches. Report misuse when it does not.
   3. Write the change, then the reply.
5. Return a stored reply with its status, its headers, and `Idempotency-Replayed: true`.
6. Delete expired rows in batches in the background.

## Invariants

- The key and the write commit together or not at all. A failed write leaves the key unused.
- A key belongs to a tenant, a subject, and an operation.
- The same key with different input is an error, never a replay.
- A second request never waits for the first one.
- Calls to other systems happen through the outbox, not inside the transaction.

## Proof

- `a_key_in_use_reports_in_progress_at_once`: the first request hangs, and the second one gets its answer.
- `concurrent_retries_insert_one_widget`: eight parallel requests create one row.
- `a_failed_create_does_not_consume_its_key`: the key is free after a conflict.
- `retry_replays_the_same_bytes`: the replayed body is identical.
- `make verify` and `make test-integration`

Example: [`db/widgets.rs`](../reference/exampleservice/crates/service/src/db/widgets.rs) and [`postgres.rs`](../reference/exampleservice/crates/service/tests/it/postgres.rs).
