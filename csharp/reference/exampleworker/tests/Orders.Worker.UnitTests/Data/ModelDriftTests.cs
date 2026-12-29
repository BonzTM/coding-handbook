using Microsoft.EntityFrameworkCore;

using Orders.Worker.Infrastructure.Data;

using Xunit;

namespace Orders.Worker.UnitTests.Data;

/// <summary>A model change without a migration fails the offline gate.</summary>
public sealed class ModelDriftTests
{
    [Fact]
    public void Model_MatchesTheLatestMigration()
    {
        var options = new DbContextOptionsBuilder<WorkerDbContext>();
        options.UseWorkerDatabase("Host=unused");
        using var db = new WorkerDbContext(options.Options);

        Assert.False(db.Database.HasPendingModelChanges(), "Run `dotnet ef migrations add <Name>`.");
    }
}
