using Microsoft.Extensions.Diagnostics.HealthChecks;

using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Messaging;

namespace Orders.Worker.Infrastructure.Health;

/// <summary>PostgreSQL answers. The registration bounds the check to one second.</summary>
internal sealed class DatabaseReadinessCheck(DatabasePing database) : IHealthCheck
{
    public async Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => await database.AnswersAsync(cancellationToken).ConfigureAwait(false)
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("PostgreSQL does not answer.");
}

/// <summary>
/// NATS answers a ping, and the consumer can receive. A missing stream or a missing
/// right leaves the connection open, and a worker that receives nothing would look
/// healthy. The registration bounds the check to one second.
/// </summary>
internal sealed class BrokerReadinessCheck(NatsBroker broker) : IHealthCheck
{
    public async Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => broker.IsReceiving && await broker.IsReachableAsync(cancellationToken).ConfigureAwait(false)
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("The consumer cannot receive.");
}
