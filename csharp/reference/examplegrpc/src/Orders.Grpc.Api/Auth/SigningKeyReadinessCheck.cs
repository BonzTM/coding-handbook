using Microsoft.AspNetCore.Authentication.JwtBearer;
using Microsoft.Extensions.Diagnostics.HealthChecks;
using Microsoft.Extensions.Options;

namespace Orders.Grpc.Api.Auth;

/// <summary>
/// Not ready until the first signing-key fetch succeeds. After that, an outage
/// of the identity provider does not matter, because the cached keys still
/// validate tokens (platform/security.md, User And Service Tokens).
/// </summary>
internal sealed class SigningKeyReadinessCheck(IOptionsMonitor<JwtBearerOptions> options) : IHealthCheck
{
    private volatile bool _loaded;

    public async Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
    {
        if (_loaded)
        {
            return HealthCheckResult.Healthy();
        }

        var manager = options.Get(JwtBearerDefaults.AuthenticationScheme).ConfigurationManager
            ?? throw new InvalidOperationException("The JwtBearer handler has no configuration manager.");
        await manager.GetConfigurationAsync(cancellationToken).ConfigureAwait(false);
        _loaded = true;
        return HealthCheckResult.Healthy();
    }
}
