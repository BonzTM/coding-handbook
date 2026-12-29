using Microsoft.Extensions.Diagnostics.HealthChecks;

using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Messaging;

namespace Orders.Worker.Infrastructure.Health;

/// <summary>PostgreSQL answers. The registration bounds the check to one second.</summary>
internal sealed class DatabaseReadinessCheck(WorkerDbContext db) : IHealthCheck
{
    public async Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => await db.Database.CanConnectAsync(cancellationToken).ConfigureAwait(false)
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("PostgreSQL does not answer.");
}

/// <summary>NATS answers a ping. The registration bounds the check to one second.</summary>
internal sealed class BrokerReadinessCheck(NatsBroker broker) : IHealthCheck
{
    public async Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => await broker.IsReachableAsync(cancellationToken).ConfigureAwait(false)
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("NATS does not answer.");
}
