# Recipe: Add Database Feature

Use this when you add a query, a transaction or a row mapping. Rules: [database](../services/database.md).

## Files To Touch

- the port in `src/core/`
- the SQL, the row schema and the mapper in `src/db/`
- a migration when the schema changes, with [add-migration.md](add-migration.md)
- integration tests

## Steps

1. Define the port from the needs of the use case.
2. Write the SQL with placeholders, named columns, a limit and a stable order. Filter by tenant.
3. Parse each row with a schema beside the SQL. Map it to a domain value.
4. Use a transaction only when two statements belong together. Copy [transaction.ts](../reference/exampleservice/src/db/transaction.ts).
5. Keep each timeout below the deadline of the caller.

```bash
npm run test:integration
npm run verify
```

## Invariants To Preserve

- Core imports neither `pg` nor a row type.
- Another tenant sees nothing.

## Proof

- Tests on the pinned PostgreSQL cover no row, one row, a malformed row, a constraint and the boundary values.
- Transaction tests cover commit, rollback and a conflict.
- A value with SQL syntax stays a value.
- For a risky query, somebody reviewed the plan and the locks.
- `npm run verify` and the integration job are green.
