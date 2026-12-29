# Recipe: Add Database Feature

Use this when a feature needs a new table, query or transaction. [Database](../services/database.md) has the rules.

## Files To Touch

- a `Protocol` in `src/<app>/core/ports.py`
- `src/<app>/db/tables.py`, a repository module and [a migration](add-migration.md)
- `tests/fakes.py` and `tests/integration/`

## Steps

1. Define the port with core values. Every method takes the tenant.
2. Add the table and the migration.
3. Write the repository. Each method opens one `transaction()`.
4. Map rows to core values before the session closes.
5. Add the index that the query needs. Check the plan with `EXPLAIN` on realistic data.
6. Extend the fake with the same behavior, for unit tests of the use case.

## Invariants To Preserve

- `core` imports nothing from SQLAlchemy.
- No network call runs inside a transaction.
- Every query filters by tenant and has a limit.

## Proof

```bash
make test-integration
make verify
```

Prove the round trip, another tenant, a constraint failure and a rollback on PostgreSQL.
