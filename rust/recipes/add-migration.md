# Recipe: Add Migration

Use this when a feature changes the database schema.

WARNING: Never edit or delete a migration that has run outside your machine. SQLx compares checksums and refuses to continue.

## Files To Touch

- `crates/service/migrations/<timestamp>_<name>.up.sql` and `.down.sql`
- `crates/service/src/db/` for queries that use the new shape
- `.sqlx/`
- `CHANGELOG.md`

## Steps

1. Create the files:

   ```bash
   make migration NAME=<name>
   ```

2. Decide whether the running version works with the new schema. If it does not, split the change over releases:
   - Release N adds the new shape. The code writes both and reads the old one.
   - A backfill copies old rows in batches. It can run again safely.
   - Release N+1 reads the new shape.
   - Release N+2 removes the old one.
3. Write the up file. Check what it locks:
   - A new nullable column, or one with a constant default, is fast.
   - An index on a large table needs `CREATE INDEX CONCURRENTLY`. Put `-- no-transaction` on the first line and that one statement in the file. If the build is interrupted, run `DROP INDEX CONCURRENTLY` before the next attempt.
   - A new constraint starts as `NOT VALID`. Validate it in a later migration.
   - Start any other migration with `SET LOCAL lock_timeout = '2s';`, so a blocked statement gives up.
4. Write the down file so that it restores the earlier schema. If data would be lost, say so in a comment. Recovery is then a restore from backup.
5. Update the queries and run `make sqlx-prepare`.
6. Tell operators in the changelog.

## Invariants

- Old and new code both work with the schema.
- A removal ships in a later release than the code that stopped using it.
- The migration job runs before the rollout.

## Proof

- `make test-db` includes `migrations_apply_revert_and_reapply`.
- For a table with production volume, the migration ran against a copy and its time was recorded.
- The previous release's tests pass against the new schema.
- `make verify`
