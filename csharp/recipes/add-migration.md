# Recipe: Add Migration

Use this for every change of the schema. [database.md](../services/database.md#migrations) has the rules.

## Files To Touch

- the entity and its configuration
- `src/Orders.Infrastructure/Data/Migrations/`: the migration, its designer file and the snapshot
- the code that reads and writes the new shape
- `tests/Orders.IntegrationTests/`

## Steps

1. Change the model. Then create the migration:

   ```bash
   dotnet tool restore
   dotnet ef migrations add AddOrderNote --project src/Orders.Infrastructure --output-dir Data/Migrations
   ```

2. Classify the change:

   | Change | Releases |
   |---|---|
   | nullable column, column with a default, new table, new index | one |
   | drop, rename, smaller type, `NOT NULL` on existing rows, new unique constraint | four, in the [order of the platform](../../platform/operations.md#data) |

3. Read `Up` and `Down`. A rename can appear as a drop and an add, which deletes the data. Complete the `Down` by hand. It restores the old shape.
4. Read the SQL. It is what runs in production:

   ```bash
   dotnet ef migrations script --idempotent --project src/Orders.Infrastructure
   ```

5. Consider the locks. On a large table, create an index with `migrationBuilder.Sql("CREATE INDEX CONCURRENTLY ...;", suppressTransaction: true)`, in its own migration and with the semicolon. For an administrator, write that script without `--idempotent`: `dotnet ef migrations script <From> <To>`. The idempotent form puts each statement into a block, and PostgreSQL refuses this index there. Copy old rows in batches, with a job that can run again.
6. Write into the pull request how to go back: which previous migration is safe, and where only a restore helps.

## Invariants To Preserve

- A migration that has shipped never changes. Append a new one.
- Old and new code both run on the new schema during the rollout.
- A migration needs no manual step, or the runbook names it.
- Only the migration Job changes the schema.

## Proof

- `dotnet ef migrations has-pending-model-changes --project src/Orders.Infrastructure` finds nothing.
- On a PostgreSQL container: apply all, go back with `dotnet ef database update <PreviousMigration>`, and apply again.
- For a change over four releases: the tests of the previous release pass on the new schema.
- The SQL is in the pull request.
- `pwsh ./verify.ps1 -Integration`
