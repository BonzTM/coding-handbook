# Recipe: Add Database Feature

Use this when a feature changes tables, queries or transactions. [database.md](../services/database.md) has the rules.

## Files To Touch

- the domain type and the port in `src/Orders.Core/`
- `src/Orders.Infrastructure/Data/Configurations/<Type>Configuration.cs`
- a migration ([add-migration.md](add-migration.md))
- the repository in `src/Orders.Infrastructure/Data/Repositories/`
- the in-memory fake in `tests/Orders.UnitTests/Fakes/`
- `tests/Orders.IntegrationTests/`

## Steps

1. Write the domain type and extend the port in Core. The port takes the tenant and a `CancellationToken`.
2. Map the type: key, lengths, unique constraints, an index for each new filter and sort. Add `IsRowVersion()` when two callers can change the same row.
3. Create the migration, and read its SQL.
4. Write the query with LINQ. Filter by tenant. Give a list a limit and a stable order.
5. Translate a constraint violation to a domain exception in the repository.
6. Decide the transaction. One `SaveChangesAsync` is the default. For more, follow the [transaction rules](../services/database.md#transaction-rules).
7. Update the fake, so that it behaves in the same way for conflicts and missing rows.

## Invariants To Preserve

- No EF Core or Npgsql type outside Infrastructure.
- The previous version of the application still runs on the new schema.
- The schema changes only with `--migrate`.
- Every query has the tenant.

## Proof

- An integration test on PostgreSQL for the new path, for each constraint, and for a row of another tenant.
- `HasPendingModelChanges()` is false.
- `pwsh ./verify.ps1 -Integration`
