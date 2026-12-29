# Recipe: Add Database Feature

Use this when a feature needs a new query, table or transaction. Rules: [database.md](../services/database.md). Example: [internal/db](../reference/exampleservice/internal/db/).

## Files To Touch

- `internal/db/migrations/`, see [add-migration.md](add-migration.md)
- `internal/db/queries.sql` and the generated `sqlcgen/`
- `internal/db/` for the method, and `internal/core/` for its interface
- the integration tests

## Steps

1. Add the method to the interface in `internal/core`, in domain types.
2. Write the migration and the query. Filter tenant data by `tenant_id`. Give a list a `LIMIT`.
3. Run `make gen`.
4. Write the method. Map a driver error to a domain error, for example a unique violation to "name taken". Pass every other one through `failed` or `driverError`, also the one of `Scan`.
5. When two writes belong together, put them in one transaction with one owner.
6. Read the plan of the query with `EXPLAIN (ANALYZE, BUFFERS)` on realistic data.

## Invariants

- No driver or generated type leaves `internal/db`, and no [text of the driver](../foundations/errors-and-logging.md#keep-the-text-of-libraries-out).
- No call to another system in a transaction.
- The memory store of the reference passes the same tests as PostgreSQL, or you delete it.

## Proof

- An integration test for the result, for each constraint and for a rollback.
- An integration test with two transactions at the same time when they touch the same row.
- `make verify` and `make integration`
