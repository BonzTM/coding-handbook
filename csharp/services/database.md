# Database

How a service stores data with EF Core and PostgreSQL. The [data rules](../../platform/operations.md#data) of the platform set the names, the TLS mode and the order of a breaking schema change. [exampleservice](../reference/exampleservice/README.md) is the compiled version of this page.

## Default Approach

- Use EF Core with Npgsql, and one `DbContext` for each service in `<App>.Infrastructure/Data/`.
- Core declares the ports. Infrastructure implements them. Core never sees EF Core.
- Reads do not track. A write asks for tracking.

```text
src/Orders.Infrastructure/Data/
  OrdersDbContext.cs
  OrdersDbContextOptions.cs   provider, naming, retries, no tracking
  Configurations/             one IEntityTypeConfiguration<T> for each entity
  Migrations/                 only ever appended
  Repositories/
```

`UseOrdersDatabase` in `OrdersDbContextOptions` holds the provider settings. The host, the tools and the tests call it. A test with its own settings would prove another configuration.

### DbContext Discipline

- A `DbContext` is one unit of work. It is not safe for several threads. Register it with `AddDbContextPool`, and never keep it in a singleton or in a field that lives longer than the scope.
- A worker creates one scope for each unit of work. A context that lives for hours collects entities and old values.
- `UseQueryTrackingBehavior(QueryTrackingBehavior.NoTracking)` is set once. A write loads with `.AsTracking()`.
- A repository returns a domain type or a projection, never `IQueryable`. The caller could otherwise build an expensive query without knowing it.
- Pass the token to every call.

### Connection Pool Sizing

`AddDbContextPool` reuses context objects. The connections belong to the pool of Npgsql, and the connection string sizes it. Set all four limits:

| Setting | Default | Rule |
|---|---|---|
| `Maximum Pool Size` | 100 | the connections of the server divided by the number of replicas, minus a reserve for migrations and administration. PostgreSQL allows 100 in total by default, so two replicas with the default of Npgsql can use it up. |
| `Minimum Pool Size` | 0 | a few, so that a quiet period does not cost a new connection for each request |
| `Connection Lifetime` | 3600 s | shorter than the timeout of a proxy or a load balancer. After a failover, a connection stays at the old server until it ends. |
| `Connection Idle Lifetime` | 300 s | how fast the pool shrinks |

- When the pool is empty, a caller waits for `Timeout` (15 s) and then gets "the connection pool has been exhausted". Waiting requests come before errors, so watch the pool with the meter `Npgsql` ([observability.md](../operations/observability.md#metrics)).
- The [readiness check](http-services.md#health-endpoints) has one more connection for each replica, outside this pool.
- Limits that are too short cost a new TLS connection every few requests.
- Keep the command timeout inside the deadline of the request. Its default is 30 s.

### Query Hygiene

- Load only what the caller needs, with `Select`. Use `Include` for a write that changes the aggregate, and `AsSplitQuery()` when two collections would multiply the rows.
- Lazy loading is forbidden. It hides one query for each row.
- A list has a page size and a stable order. Read the next page by key, as the repository of the reference does, and add an index for the filter and the sort.
- Write raw SQL only with `FromSql` or `SqlQuery` and interpolation, which makes parameters. Never join strings, and never pass input to `FromSqlRaw`.
- Compile a query with `EF.CompileAsyncQuery` only on a path that you measured.
- Dapper needs an [ADR](../../platform/process/decision-records.md) with a measurement. It stays behind the same port, with parameters, on the schema of the migrations.

### Transaction Rules

Add every row that belongs together, then call `SaveChangesAsync` once. That call is atomic and safe to retry.

```csharp
db.Orders.Add(order);
db.OutboxMessages.Add(outgoing);
await db.SaveChangesAsync(cancellationToken);
```

`EnableRetryOnFailure` runs a failed unit of work again, so an explicit transaction must survive a second run.

WARNING: Do not call plain `SaveChangesAsync` inside a retried transaction. It marks the entities as saved. If the commit then fails, the retry writes nothing for them and reports success.

Keep the changes pending until the commit, and tell EF Core how to check a commit whose answer was lost ([guidance](https://learn.microsoft.com/ef/core/miscellaneous/connection-resiliency#transaction-commit-failure-and-the-idempotency-issue)):

```csharp
await db.Database.CreateExecutionStrategy().ExecuteInTransactionAsync(
    db,
    operation: (context, token) => context.SaveChangesAsync(acceptAllChangesOnSuccess: false, token),
    verifySucceeded: (context, token) => context.Orders.AsNoTracking().AnyAsync(o => o.Id == order.Id, token),
    cancellationToken);
db.ChangeTracker.AcceptAllChanges();
```

- When the work reads before it writes, build all its state inside the delegate. Use a new context for each attempt, or call `ChangeTracker.Clear()` first.
- Send metrics, audit records and messages after the commit, outside the delegate. A retry would repeat them.
- No network call inside a transaction, except the [outbox relay](eventing-and-messaging.md#outbox-and-relay). It holds a connection and locks while it waits.
- The use case owns the transaction. A repository does not commit for others.
- Copy [CommitRetryTests](../reference/exampleservice/tests/Orders.IntegrationTests/CommitRetryTests.cs) for each explicit transaction. It fails the first commit.

### Migrations

Follow [add-migration.md](../recipes/add-migration.md). EF Core migrations are the default. Flyway, Liquibase or DbUp need an ADR.

- `--migrate` applies the migrations and ends. A Job runs it before the rollout ([deployment.md](../operations/deployment.md#production-migrations)). An administrator who applies SQL by hand gets the output of `dotnet ef migrations script --idempotent`, or the [plain form](../recipes/add-migration.md#steps) for a concurrent index.
- A normal start never migrates. Several replicas would do it at the same time, and nobody could stop a destructive change.
- Write a complete `Down`, also where the tool leaves it empty.
- Never edit, rename or reorder a migration that has shipped. Append one.
- An additive change ships in one release: a nullable column or one with a default, a table, an index.
- A breaking change (drop, rename, smaller type, `NOT NULL`) needs [four releases](../../platform/operations.md#data).

### Naming

- `UseSnakeCaseNamingConvention()` gives the whole model snake_case names.
- Map money as a complex property. It becomes `total_amount_minor` and `total_currency`.
- Store an enum as its published name, not as a number ([data-modeling.md](../foundations/data-modeling.md)).

### Typed IDs

Convert each ID type once, by convention:

```csharp
protected override void ConfigureConventions(ModelConfigurationBuilder configurationBuilder)
{
    configurationBuilder.Properties<OrderId>().HaveConversion<OrderIdConverter>();
}

internal sealed class OrderIdConverter() : ValueConverter<OrderId, Guid>(
    id => id.Value, value => new OrderId(value));
```

### Concurrency Tokens

Without a token, the second of two writers silently deletes the change of the first. Map the system column `xmin`. It costs nothing, and every update changes it.

```csharp
builder.Property(o => o.Version).IsRowVersion(); // uint
```

WARNING: The provider also reports a deadlock (40P01) and a serialization failure (40001) as `DbUpdateConcurrencyException`. The client would get "stale version" for them. Filter on the inner exception. The execution strategy then retries the transient error.

```csharp
catch (DbUpdateConcurrencyException ex) when (ex.InnerException is not PostgresException)
{
    throw new OrderVersionConflictException(order.Id);
}
```

After a conflict, load the row again and decide again, or return the conflict to the caller. A retry with only the new version deletes the other change.

### Unique Violations

Let the constraint decide. A `SELECT` before the insert loses the race.

```csharp
catch (DbUpdateException ex) when (ex.InnerException is PostgresException
{
    SqlState: PostgresErrorCodes.UniqueViolation,
    ConstraintName: OrderConfiguration.TenantExternalReferenceIndex,
})
{
    throw new DuplicateOrderException(order.ExternalReference);
}
```

Compare the state **and** the name of the constraint. A table with two constraints has two different errors.

### Outbox And Inbox

Both are normal tables and migrations of the service ([eventing-and-messaging.md](eventing-and-messaging.md)).

## Common Mistakes And Forbidden Patterns

- A shared or long-lived `DbContext`.
- `IQueryable` outside Infrastructure.
- A test with a mocked `DbSet` or the InMemory provider.
- An explicit transaction outside the execution strategy.
- `DbUpdateException` without a look at the state and the constraint.
- A breaking migration in the release of the code that needs it.
- A database change and a publish without an outbox.

## Verification And Proof

- `HasPendingModelChanges()` is false in a unit test. It needs no database, so the offline gate finds a missing migration.
- Apply, roll back and apply again on PostgreSQL.
- A test reads `information_schema.columns` and finds only snake_case names.
- A duplicate insert gives the domain exception. Two conflicting updates give one conflict.
- Two transactions that lock rows in the opposite order both succeed after a retry.
- The first commit of each explicit transaction fails once in a test.
- For a breaking change: the previous code passes its tests on the new schema.
- A load test at the expected peak shows no waiting for the pool.
- Run `pwsh ./verify.ps1 -Integration`.
