# Recipe: Add Migration

Use this when the PostgreSQL schema changes. Rules: [migrations](../services/database.md#migrations).

## Files To Touch

- `migrations/<timestamp>_<name>.sql`
- affected SQL, row schemas and mappers under `src/db/`
- integration tests
- changelog and rollout notes

## Steps

1. Create the file. Fill in the up part and the down part.

   ```bash
   npm run migrate:create -- <name>
   ```

2. Classify the change: additive, backfill, constraint, destructive or long-locking.
3. For a rename, a removal, a narrower type or a new required column, follow the four releases of the [operations contract](../../platform/operations.md#data).
4. Keep the previous application version working against the new schema.
5. Make a backfill bounded, resumable, repeatable and observable. Run it apart from the migration.
6. Measure the lock time of risky DDL on production-size data.
7. Write how to repair forward. A down migration does not restore lost data.

## Invariants To Preserve

- Migrations run in one job before the rollout, never at application start.
- A migration that reached an environment never changes. Correct it with a new one.
- No column goes away while running code reads or writes it.

## Proof

- `npm run test:integration` applies every migration to an empty database with the deployment command.
- The new migration applies to the previous schema.
- The previous version reads and writes against the new schema.
- A backfill continues after an interruption.
- `npm run verify` is green.
