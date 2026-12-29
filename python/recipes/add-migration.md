# Recipe: Add Migration

Use this for every change to the PostgreSQL schema.

## Files To Touch

- `src/<app>/db/tables.py`
- `alembic/versions/<NNNN>_<slug>.py`
- repositories and `tests/integration/`

## Steps

1. Change `tables.py`.
2. Start a database and apply the current history: `docker compose up --wait postgres && uv run --env-file .env alembic upgrade head`.
3. Generate a candidate: `uv run --env-file .env alembic revision --autogenerate --rev-id <NNNN> -m "<description>"`.
4. Review every operation. Alembic [does not detect everything](https://alembic.sqlalchemy.org/en/latest/autogenerate.html#what-does-autogenerate-detect-and-what-does-it-not-detect), for example a rename.
5. Delete unrelated operations. Give each constraint and index a name. Check defaults, nullability and types.
6. For each operation, find the lock that it takes, and if it rewrites the table. `lock_timeout` limits the wait for a lock, not how long the migration holds it. Add a constraint to a large table as `NOT VALID`, and validate it in a later transaction.
7. Spread a breaking change over [four releases](../../platform/operations.md#data). Backfill in small batches that can restart.
8. Create an index on a large table concurrently, alone in its own revision:

   ```python
   with op.get_context().autocommit_block():
       op.execute("SET lock_timeout = 0")  # this wait blocks no traffic; a timeout leaves an invalid index
       op.create_index("ix_orders_sku", "orders", ["sku"], postgresql_concurrently=True)
       op.execute("RESET lock_timeout")
   ```


9. Write an honest `downgrade()`. If data is lost, say so in its docstring.

## Invariants To Preserve

- The previous application version works on the new schema.
- An applied revision never changes.
- Only the migration Job runs Alembic against a shared database.

## Proof

```bash
make test-integration
```

`test_migrations.py` applies the history, reverses it, applies it again and compares it with the metadata. For a data migration, add a test that starts from the old shape. For a breaking change, run the tests of the previous release against the new schema.
