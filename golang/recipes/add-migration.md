# Recipe: Add Migration

Use this when the schema changes. Rules: [database.md](../services/database.md#migrations).

## Files To Touch

- `internal/db/migrations/NNNNN_<verb>_<object>.sql` with the next number
- `internal/db/queries.sql` and the generated code
- `CHANGELOG.md`

## Steps

1. Decide whether the running version works with the new schema. If not, spread the change over the [four releases of the platform](../../platform/operations.md#data). The migration runs before the new code, so a drop is safe only when no running version reads **or writes** the old shape.
   - Start a release only when the previous one runs on every instance.
   - Run the backfill to its end before the release that reads the new shape. Make it repeatable, because it can stop in the middle.
2. Write the file:

   ```sql
   -- +goose Up
   ALTER TABLE orders ADD COLUMN note TEXT;

   -- +goose Down
   ALTER TABLE orders DROP COLUMN note;
   ```

3. For an index on a table with traffic, use a file of its own:

   ```sql
   -- +goose NO TRANSACTION
   -- +goose Up
   CREATE INDEX CONCURRENTLY orders_note_idx ON orders (note);

   -- +goose Down
   DROP INDEX CONCURRENTLY orders_note_idx;
   ```

4. For a `NOT NULL` or a foreign key on a large table, add the constraint with `NOT VALID` first. Run `VALIDATE CONSTRAINT` in the next migration.
5. Run `make gen` and `make integration`.

## Invariants

- One subject for each file. A file that ran in another environment never changes.
- A large copy runs in batches outside the migration, so it holds no long lock.
- A migration waits at most five seconds for a lock and then fails. Run the Job again.

## Proof

- The integration suite applies all migrations to an empty schema, takes them back and applies them again. A `Down` that never ran does not work when you need it. If a `Down` cannot restore the old state, leave its part empty and say so in the file.
- `go run ./cmd/<app> -migrate` works two times in a row.
- The tests of the previous version pass on the new schema.
