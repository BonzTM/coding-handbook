using Microsoft.AspNetCore.Diagnostics.HealthChecks;
using Microsoft.Extensions.Diagnostics.HealthChecks;

namespace Orders.Worker.Lifecycle;

/// <summary>
/// Readiness for start and stop. A worker has no drain delay, because nothing
/// routes requests to it: it can stop reading at once.
/// </summary>
internal sealed class ReadinessGate(IHostApplicationLifetime lifetime) : IHealthCheck
{
    public Task<HealthCheckResult> CheckHealthAsync(
        HealthCheckContext context, CancellationToken cancellationToken = default)
        => Task.FromResult(
            lifetime.ApplicationStarted.IsCancellationRequested && !lifetime.ApplicationStopping.IsCancellationRequested
                ? HealthCheckResult.Healthy()
                : HealthCheckResult.Unhealthy("The worker is starting or stopping."));
}

/// <summary>Probes and the shutdown budget (platform/operations.md, Probes and Deadlines).</summary>
internal static class WorkerLifecycle
{
    /// <summary>
    /// One attempt (10 s) plus its settlement (5 s). The telemetry flush (5 s)
    /// follows, so the sum stays below the termination grace of 30 s.
    /// </summary>
    private static readonly TimeSpan _inFlightTimeout = TimeSpan.FromSeconds(20);

    private const string ReadyTag = "ready";

    public static WebApplicationBuilder AddWorkerLifecycle(this WebApplicationBuilder builder)
    {
        ArgumentNullException.ThrowIfNull(builder);
        builder.Services.AddHealthChecks().AddCheck<ReadinessGate>("accepting", tags: [ReadyTag]);
        builder.Services.Configure<HostOptions>(options => options.ShutdownTimeout = _inFlightTimeout);
        return builder;
    }

    public static void MapProbes(this IEndpointRouteBuilder routes)
    {
        ArgumentNullException.ThrowIfNull(routes);
        routes.MapHealthChecks("/livez", new HealthCheckOptions { Predicate = _ => false }).DisableHttpMetrics();
        routes.MapHealthChecks("/readyz", new HealthCheckOptions
        {
            Predicate = registration => registration.Tags.Contains(ReadyTag),
        }).DisableHttpMetrics();
    }
}
