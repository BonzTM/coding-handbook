using Microsoft.EntityFrameworkCore;

namespace Orders.Infrastructure.Data;

/// <summary>
/// The provider settings, in one place for the host, the design-time tools and
/// the tests. A test with other settings proves another application.
/// </summary>
public static class OrdersDbContextOptions
{
    public static DbContextOptionsBuilder UseOrdersDatabase(
        this DbContextOptionsBuilder options, string connectionString)
    {
        ArgumentNullException.ThrowIfNull(options);
        return options
            .UseNpgsql(connectionString, npgsql => npgsql.EnableRetryOnFailure())
            .UseSnakeCaseNamingConvention()
            .UseQueryTrackingBehavior(QueryTrackingBehavior.NoTracking);
    }
}
