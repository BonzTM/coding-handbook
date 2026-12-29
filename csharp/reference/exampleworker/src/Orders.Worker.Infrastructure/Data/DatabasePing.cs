using System.Data.Common;

using Microsoft.Extensions.Options;

using Npgsql;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// Asks PostgreSQL over one connection of its own (platform/operations.md, Probes).
/// A check in the pool of the application would wait while all connections are in
/// use, and a busy replica would look like a broken one. The query does not go
/// through EF Core, which would retry it for up to a minute.
/// </summary>
internal sealed class DatabasePing : IAsyncDisposable
{
    private readonly NpgsqlDataSource _source;

    public DatabasePing(IOptions<DatabaseOptions> options)
    {
        ArgumentNullException.ThrowIfNull(options);
        var connection = new NpgsqlConnectionStringBuilder(options.Value.Default)
        {
            ApplicationName = "readiness",
            MinPoolSize = 0,
            MaxPoolSize = 1,
            Timeout = 2,
            CommandTimeout = 2,
        };
        _source = new NpgsqlDataSourceBuilder(connection.ConnectionString) { Name = "readiness" }
            .ConfigureTracing(tracing => tracing.ConfigureCommandFilter(_ => false)) // no trace for each probe
            .Build();
    }

    public async Task<bool> AnswersAsync(CancellationToken cancellationToken)
    {
        try
        {
            await using var command = _source.CreateCommand("SELECT 1");
            await command.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false);
            return true;
        }
        catch (DbException)
        {
            return false;
        }
    }

    public ValueTask DisposeAsync() => _source.DisposeAsync();
}
