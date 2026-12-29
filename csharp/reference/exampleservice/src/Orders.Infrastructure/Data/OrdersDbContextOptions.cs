using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Microsoft.Extensions.Logging;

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
            .UseQueryTrackingBehavior(QueryTrackingBehavior.NoTracking)
            .ConfigureWarnings(warnings => warnings.Log(
                // The boundary decides whether a failure is an error, and logs it once.
                // A duplicate, for example, is a normal 409.
                (CoreEventId.SaveChangesFailed, LogLevel.Debug),
                (CoreEventId.QueryIterationFailed, LogLevel.Debug),
                (RelationalEventId.CommandError, LogLevel.Debug),
                (RelationalEventId.ConnectionError, LogLevel.Debug)));
    }
}
