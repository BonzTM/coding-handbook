using System.ComponentModel.DataAnnotations;

using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Design;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>The <c>ConnectionStrings</c> section.</summary>
public sealed class DatabaseOptions
{
    public const string SectionName = "ConnectionStrings";

    [Required(ErrorMessage = "ConnectionStrings:Default is required.")]
    public string Default { get; init; } = string.Empty;
}

/// <summary>The provider settings, in one place for the host, the design-time tools and the tests.</summary>
public static class WorkerDbContextOptions
{
    public static DbContextOptionsBuilder UseWorkerDatabase(
        this DbContextOptionsBuilder options, string connectionString)
    {
        ArgumentNullException.ThrowIfNull(options);
        return options
            .UseNpgsql(connectionString, npgsql => npgsql.EnableRetryOnFailure())
            .UseSnakeCaseNamingConvention()
            .UseQueryTrackingBehavior(QueryTrackingBehavior.NoTracking);
    }
}

/// <summary>Lets `dotnet ef` create a migration without a database or a running host.</summary>
internal sealed class WorkerDbContextDesignFactory : IDesignTimeDbContextFactory<WorkerDbContext>
{
    public WorkerDbContext CreateDbContext(string[] args)
    {
        var options = new DbContextOptionsBuilder<WorkerDbContext>();
        options.UseWorkerDatabase("Host=localhost;Database=design");
        return new WorkerDbContext(options.Options);
    }
}
