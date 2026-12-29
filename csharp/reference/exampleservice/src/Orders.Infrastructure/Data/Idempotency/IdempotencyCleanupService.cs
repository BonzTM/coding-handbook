using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Options;

namespace Orders.Infrastructure.Data.Idempotency;

/// <summary>
/// Deletes expired idempotency records, so that the table stays small. It is
/// retention, not recovery: the runner already ignores an expired record, and
/// two replicas that delete at the same time do no harm.
/// </summary>
public sealed partial class IdempotencyCleanupService(
    IServiceScopeFactory scopes,
    TimeProvider time,
    IOptions<IdempotencyOptions> options,
    ILogger<IdempotencyCleanupService> logger) : BackgroundService
{
    private const int BatchSize = 1_000;

    /// <summary>Deletes every record that is expired now, in batches that keep each lock short.</summary>
    public async Task<int> DeleteExpiredAsync(CancellationToken cancellationToken)
    {
        await using var scope = scopes.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<OrdersDbContext>();
        var cutoff = time.GetUtcNow() - options.Value.Ttl;
        int total = 0;
        int deleted;
        do
        {
            deleted = await db.IdempotencyRecords
                .Where(r => r.CreatedAt <= cutoff)
                .OrderBy(r => r.CreatedAt)
                .Take(BatchSize)
                .ExecuteDeleteAsync(cancellationToken)
                .ConfigureAwait(false);
            total += deleted;
        }
        while (deleted == BatchSize);

        return total;
    }

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        using var timer = new PeriodicTimer(options.Value.CleanupInterval, time);
        while (await timer.WaitForNextTickAsync(stoppingToken).ConfigureAwait(false))
        {
            try
            {
                int deleted = await DeleteExpiredAsync(stoppingToken).ConfigureAwait(false);
                LogDeleted(deleted);
            }
#pragma warning disable CA1031 // The loop is the boundary: the next tick retries, and a failed cleanup must not stop the host.
            catch (Exception exception) when (exception is not OperationCanceledException)
#pragma warning restore CA1031
            {
                LogFailed(exception);
            }
        }
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "expired idempotency records deleted")]
    private partial void LogDeleted(int deletedCount);

    [LoggerMessage(Level = LogLevel.Error, Message = "idempotency cleanup failed")]
    private partial void LogFailed(Exception exception);
}
