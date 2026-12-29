using System.Reflection;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>The three fields that every log record and every OpenTelemetry resource carries.</summary>
internal sealed record ServiceIdentity(string Name, string Version, string Environment)
{
    public const string DefaultName = "orders-grpc";

    public static ServiceIdentity From(IConfiguration configuration, IHostEnvironment environment)
    {
        ArgumentNullException.ThrowIfNull(configuration);
        ArgumentNullException.ThrowIfNull(environment);
        string version = typeof(ServiceIdentity).Assembly
            .GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion ?? "0.0.0-dev";
#pragma warning disable CA1308 // The shared log format has lowercase environment names. This is output, not a comparison.
        string name = environment.EnvironmentName.ToLowerInvariant();
#pragma warning restore CA1308
        return new ServiceIdentity(configuration["OTEL_SERVICE_NAME"] ?? DefaultName, version, name);
    }
}
