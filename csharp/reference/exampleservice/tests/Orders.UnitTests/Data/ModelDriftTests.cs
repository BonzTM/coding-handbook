using Microsoft.EntityFrameworkCore;

using Orders.Infrastructure.Data;

using Xunit;

namespace Orders.UnitTests.Data;

/// <summary>
/// A model change without a migration fails the offline gate
/// (csharp/services/database.md, Migrations). It needs no database.
/// </summary>
public sealed class ModelDriftTests
{
    [Fact]
    public void Model_MatchesTheLatestMigration()
    {
        var options = new DbContextOptionsBuilder<OrdersDbContext>();
        options.UseOrdersDatabase("Host=unused");
        using var db = new OrdersDbContext(options.Options);

        Assert.False(db.Database.HasPendingModelChanges(), "Run `dotnet ef migrations add <Name>`.");
    }
}
