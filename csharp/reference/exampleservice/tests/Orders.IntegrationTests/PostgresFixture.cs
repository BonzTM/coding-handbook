using DotNet.Testcontainers.Containers;
using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Npgsql;
using Orders.Core.Identity;
using Orders.Core.Orders;
using Orders.Infrastructure.Data;
using Testcontainers.PostgreSql;
using Xunit;

[assembly: AssemblyFixture(typeof(Orders.IntegrationTests.PostgresFixture))]

namespace Orders.IntegrationTests;

/// <summary>
/// One PostgreSQL container for the assembly, with the committed migrations
/// (csharp/quality/testing.md, Integration Defaults). Each test uses its own
/// tenant, so the tests share the database safely.
/// </summary>
public sealed class PostgresFixture : IAsyncLifetime
{
    private readonly PostgreSqlContainer _container =
        new PostgreSqlBuilder("postgres:19.0-alpine") // the image of docker-compose.yml
            .Build();

    /// <summary>The user of the application. A test with the owner would not notice a missing right.</summary>
    public string ConnectionString => new NpgsqlConnectionStringBuilder(_container.GetConnectionString())
    {
        Username = "app",
        Password = "app",
    }.ConnectionString;

    /// <summary>The user of the migrations.</summary>
    public string OwnerConnectionString => _container.GetConnectionString();

    public static TenantId NewTenant() => new($"t-{Guid.NewGuid():N}");

    public static Order NewOrder(TenantId tenant, string reference, DateTimeOffset? createdAt = null)
        => Order.Create(tenant, reference, "cust-1", 1, new Money(1999, "USD"), createdAt ?? DateTimeOffset.UtcNow);

    /// <summary>One context for each unit of work, with the settings of the host.</summary>
    public OrdersDbContext CreateContext(params IInterceptor[] interceptors)
    {
        var options = new DbContextOptionsBuilder<OrdersDbContext>();
        options.UseOrdersDatabase(ConnectionString).AddInterceptors(interceptors);
        return new OrdersDbContext(options.Options);
    }

    /// <summary>Runs a script with psql, as an administrator does.</summary>
    public Task<ExecResult> RunScriptAsync(string sql) => _container.ExecScriptAsync(sql, TestContext.Current.CancellationToken);

    public async ValueTask InitializeAsync()
    {
        await _container.StartAsync(TestContext.Current.CancellationToken);
        var owner = new DbContextOptionsBuilder<OrdersDbContext>();
        owner.UseOrdersDatabase(OwnerConnectionString);
        await using var db = new OrdersDbContext(owner.Options);
        string roles = await File.ReadAllTextAsync("roles.sql", TestContext.Current.CancellationToken);
        await db.Database.ExecuteSqlRawAsync(roles, TestContext.Current.CancellationToken);
        await db.Database.ExecuteSqlAsync(
            $"GRANT SET ON PARAMETER deadlock_timeout TO app", TestContext.Current.CancellationToken); // for DeadlockTests
        await db.Database.MigrateAsync(TestContext.Current.CancellationToken);
    }

    public async ValueTask DisposeAsync() => await _container.DisposeAsync();
}
