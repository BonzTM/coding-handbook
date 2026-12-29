using Microsoft.Extensions.Diagnostics.HealthChecks;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>True while the consumer waits for its store. Readiness and one gauge show it.</summary>
internal sealed class OutageState : IHealthCheck
{
    private volatile bool _isActive;

    public bool IsActive
    {
        get => _isActive;
        set => _isActive = value;
    }

    public Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => Task.FromResult(IsActive
            ? HealthCheckResult.Unhealthy("The consumer waits for its store.")
            : HealthCheckResult.Healthy());
}
