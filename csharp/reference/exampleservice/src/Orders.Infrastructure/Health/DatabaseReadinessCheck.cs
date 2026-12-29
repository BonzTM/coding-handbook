using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Diagnostics.HealthChecks;

using Orders.Infrastructure.Data;

namespace Orders.Infrastructure.Health;

/// <summary>
/// Reports whether PostgreSQL answers. The registration bounds the check to one
/// second. A short cache keeps frequent probes from becoming database load
/// (platform/operations.md, Probes).
/// </summary>
internal sealed class DatabaseReadinessCheck(IServiceScopeFactory scopes, TimeProvider time) : IHealthCheck
{
    private static readonly TimeSpan _cacheLifetime = TimeSpan.FromSeconds(2);

    private Snapshot? _latest;

    public async Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
    {
        var latest = Volatile.Read(ref _latest);
        if (latest is null || time.GetElapsedTime(latest.TakenAt) > _cacheLifetime)
        {
            latest = new Snapshot(time.GetTimestamp(), await CanConnectAsync(cancellationToken).ConfigureAwait(false));
            Volatile.Write(ref _latest, latest);
        }

        return latest.IsReachable
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("PostgreSQL does not answer.");
    }

    private async Task<bool> CanConnectAsync(CancellationToken cancellationToken)
    {
        await using var scope = scopes.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<OrdersDbContext>();
        return await db.Database.CanConnectAsync(cancellationToken).ConfigureAwait(false);
    }

    private sealed record Snapshot(long TakenAt, bool IsReachable);
}
