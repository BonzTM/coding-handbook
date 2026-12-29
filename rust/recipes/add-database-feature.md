# Recipe: Add Database Feature

Use this when a feature needs a new query or changes an existing one.

## Files To Touch

- `crates/service/migrations/` if the schema changes; see [add-migration.md](add-migration.md)
- `crates/core/src/store.rs` for the trait
- `crates/core/src/memory.rs` for the in-memory version
- `crates/service/src/db/`
- `.sqlx/`
- `crates/service/tests/it/postgres.rs`

## Steps

1. Start a disposable PostgreSQL server and set `DATABASE_URL`.
2. Add a method to the store trait. Name it after the use case, take `&TenantId`, and return domain types.
3. Write the statement with `query!` or `query_as!`. List the columns. Filter by tenant.
4. Convert each row through the checked constructors.
5. Map the errors a caller can act on by the name of the constraint. Wrap the rest in `Unavailable` with a `DbFault`.
6. If several statements must succeed together, use one transaction inside the method.
7. Implement the in-memory version with the same behavior, including order and conflicts.
8. Run `make sqlx-prepare` and commit `.sqlx/`.

## Invariants

- No SQL outside the storage adapter.
- Every value is a bind parameter.
- Every result set has a limit.
- No outside call happens inside a transaction.

## Proof

- A `#[sqlx::test]` covers the result, an empty result, a conflict, and another tenant.
- `make test-integration`
- `EXPLAIN (ANALYZE, BUFFERS)` with realistic data shows the intended index.
- `make verify`
