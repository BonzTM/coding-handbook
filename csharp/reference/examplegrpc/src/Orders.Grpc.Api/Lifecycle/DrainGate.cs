using Microsoft.Extensions.Diagnostics.HealthChecks;
using Microsoft.Extensions.Options;

namespace Orders.Grpc.Api.Lifecycle;

/// <summary>
/// The readiness side of start and stop (platform/operations.md, Deadlines). The
/// host calls <see cref="StoppingAsync"/> before it stops any service, so the
/// listener still accepts requests during the delay. The delay gives the platform
/// time to see the 503 and to stop routing.
/// </summary>
internal sealed class DrainGate(IOptions<ServerOptions> options, TimeProvider time)
    : IHealthCheck, IHostedLifecycleService
{
    private volatile bool _accepting;

    public Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => Task.FromResult(_accepting
            ? HealthCheckResult.Healthy()
            : HealthCheckResult.Unhealthy("The service is starting or draining."));

    public Task StartedAsync(CancellationToken cancellationToken)
    {
        _accepting = true;
        return Task.CompletedTask;
    }

    public Task StoppingAsync(CancellationToken cancellationToken)
    {
        if (!_accepting)
        {
            return Task.CompletedTask; // Nothing routes to a service that was never ready.
        }

        _accepting = false;
        var delay = options.Value.DrainDelay;
        return delay > TimeSpan.Zero ? Task.Delay(delay, time, cancellationToken) : Task.CompletedTask;
    }

    public Task StartingAsync(CancellationToken cancellationToken) => Task.CompletedTask;

    public Task StartAsync(CancellationToken cancellationToken) => Task.CompletedTask;

    public Task StopAsync(CancellationToken cancellationToken) => Task.CompletedTask;

    public Task StoppedAsync(CancellationToken cancellationToken) => Task.CompletedTask;
}
