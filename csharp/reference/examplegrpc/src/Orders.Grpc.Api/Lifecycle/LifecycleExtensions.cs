using Microsoft.AspNetCore.Diagnostics.HealthChecks;

namespace Orders.Grpc.Api.Lifecycle;

/// <summary>Probes, drain and shutdown budgets (platform/operations.md, Probes and Deadlines).</summary>
internal static class LifecycleExtensions
{
    private const string ReadyTag = "ready";

    public static WebApplicationBuilder AddLifecycle(this WebApplicationBuilder builder, ServerOptions server)
    {
        ArgumentNullException.ThrowIfNull(builder);
        ArgumentNullException.ThrowIfNull(server);
        builder.Services.AddSingleton<DrainGate>();
        builder.Services.AddHostedService(provider => provider.GetRequiredService<DrainGate>());
        builder.Services.AddHealthChecks().AddCheck<DrainGate>("accepting", tags: [ReadyTag]);

        // The host counts the drain delay and the in-flight work against this one
        // budget. The telemetry flush runs after it, when the container disposes
        // the exporters.
        builder.Services.Configure<HostOptions>(
            options => options.ShutdownTimeout = server.DrainDelay + server.InFlightTimeout);
        return builder;
    }

    /// <summary>
    /// The HTTP probes. grpc.health.v1 answers from the same checks. The probes
    /// skip authentication, rate limits, the access log and the request
    /// metrics. Without AllowAnonymous, the fallback policy would answer 401.
    /// </summary>
    public static void MapProbes(this IEndpointRouteBuilder routes)
    {
        ArgumentNullException.ThrowIfNull(routes);
        routes.MapHealthChecks("/livez", new HealthCheckOptions { Predicate = _ => false })
            .AllowAnonymous()
            .DisableHttpMetrics();
        routes.MapHealthChecks("/readyz", new HealthCheckOptions
        {
            Predicate = registration => registration.Tags.Contains(ReadyTag),
        }).AllowAnonymous().DisableHttpMetrics();
    }
}
