using System.Text.RegularExpressions;

using Microsoft.EntityFrameworkCore;

using Orders.Core.Orders;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>The schema that the committed migrations create (csharp/services/database.md).</summary>
public sealed partial class MigrationTests(PostgresFixture postgres)
{
    [Fact]
    public async Task Names_AreSnakeCase()
    {
        await using var db = postgres.CreateContext();

        string[] names = await db.Database.SqlQuery<string>($"""
            SELECT table_name || '.' || column_name AS "Value" FROM information_schema.columns
            WHERE table_schema = 'public' AND table_name <> '__EFMigrationsHistory'
            """).ToArrayAsync(TestContext.Current.CancellationToken);

        Assert.NotEmpty(names);
        Assert.All(names, name => Assert.Matches(SnakeCase(), name));
    }

    [Fact]
    public async Task Order_RoundTrips_WithTheVersionOfTheDatabase()
    {
        var token = TestContext.Current.CancellationToken;
        var order = PostgresFixture.NewOrder(PostgresFixture.NewTenant(), "ref-schema");
        await using var db = postgres.CreateContext();
        db.Orders.Add(order);
        await db.SaveChangesAsync(token);

        await using var reader = postgres.CreateContext();
        var loaded = await reader.Orders.SingleAsync(o => o.Id == order.Id, token);
        string status = await reader.Database
            .SqlQuery<string>($"""SELECT status AS "Value" FROM orders WHERE id = {order.Id.Value}""")
            .SingleAsync(token);

        Assert.NotEqual(0u, order.Version);
        Assert.Equal(order.Version, loaded.Version);
        Assert.Equal(new Money(1999, "USD"), loaded.Total);
        Assert.Equal("pending", status);
    }

    [GeneratedRegex("^[a-z0-9_]+[.][a-z0-9_]+$")]
    private static partial Regex SnakeCase();
}
