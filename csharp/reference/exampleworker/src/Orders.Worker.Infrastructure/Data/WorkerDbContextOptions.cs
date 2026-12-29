using System.ComponentModel.DataAnnotations;

using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Design;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Options;

using Npgsql;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>The <c>ConnectionStrings</c> section.</summary>
public sealed class DatabaseOptions
{
    public const string SectionName = "ConnectionStrings";

    [Required(ErrorMessage = "ConnectionStrings:Default is required.")]
    public string Default { get; init; } = string.Empty;
}

/// <summary>
/// Requires TLS with verification of the server outside Development and Test
/// (platform/operations.md, Data). The default mode of Npgsql is Prefer, which
/// falls back to plaintext without an error.
/// </summary>
internal sealed class DatabaseOptionsValidator(IHostEnvironment environment) : IValidateOptions<DatabaseOptions>
{
    public ValidateOptionsResult Validate(string? name, DatabaseOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (environment.IsDevelopment() || environment.IsEnvironment("Test") || string.IsNullOrEmpty(options.Default))
        {
            return ValidateOptionsResult.Success; // [Required] reports an empty value.
        }

        var connection = new NpgsqlConnectionStringBuilder(options.Default);
        if (connection.SslMode != SslMode.VerifyFull)
        {
            return ValidateOptionsResult.Fail(
                "ConnectionStrings:Default needs SSL Mode=VerifyFull outside Development and Test.");
        }

        return connection.IncludeErrorDetail
            ? ValidateOptionsResult.Fail(
                "ConnectionStrings:Default has Include Error Detail. The detail quotes the values of a row.")
            : ValidateOptionsResult.Success;
    }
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
