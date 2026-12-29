using Microsoft.Extensions.Diagnostics.HealthChecks;

namespace Orders.Grpc.Api.Auth;

/// <summary>
/// Not ready until the first keys arrive, and again when they are too old. A
/// shorter outage of the identity provider does not matter
/// (platform/security.md, User And Service Tokens).
/// </summary>
internal sealed class SigningKeyReadinessCheck(SigningKeyCache keys) : IHealthCheck
{
    public Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => Task.FromResult(keys.IsUsable
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("No usable signing keys."));
}
