using System.ComponentModel.DataAnnotations;

namespace Orders.Grpc.Api;

/// <summary>
/// Listeners, limits and shutdown budgets (platform/operations.md, Ports and
/// Deadlines). gRPC and the probes need separate ports, because HTTP/1.1 and
/// HTTP/2 cannot share a listener without TLS.
/// </summary>
internal sealed class ServerOptions
{
    public const string SectionName = "Server";

    [Range(1, 65535)]
    public int GrpcPort { get; init; } = 9090;

    [Range(1, 65535)]
    public int ProbesPort { get; init; } = 8080;

    /// <summary>The longest time for one RPC, also when the client asks for more.</summary>
    [Range(typeof(TimeSpan), "00:00:00.100", "00:10:00")]
    public TimeSpan MaxRpcDuration { get; init; } = TimeSpan.FromSeconds(10);

    [Range(1_024, 32 * 1024 * 1024)]
    public int MaxMessageBytes { get; init; } = 1024 * 1024;

    /// <summary>
    /// Calls in progress. The next one gets RESOURCE_EXHAUSTED at once. An open stream
    /// counts for its whole life. Size it with a load test.
    /// </summary>
    [Range(1, 100_000)]
    public int MaxConcurrentCalls { get; init; } = 200;

    /// <summary>For each port. A gRPC client needs one connection for all its calls.</summary>
    [Range(1, 100_000)]
    public int MaxConnections { get; init; } = 1_000;

    /// <summary>Reflection publishes the complete schema without a token. Use it in Development.</summary>
    public bool EnableReflection { get; init; }

    /// <summary>
    /// Longer than the idle timeout of the proxy in front. A shorter one closes a
    /// connection that the proxy is about to use.
    /// </summary>
    [Range(typeof(TimeSpan), "00:00:05", "01:00:00")]
    public TimeSpan KeepAliveTimeout { get; init; } = TimeSpan.FromSeconds(120);

    /// <summary>How long readiness fails while the listener still accepts calls.</summary>
    [Range(typeof(TimeSpan), "00:00:00", "00:01:00")]
    public TimeSpan DrainDelay { get; init; } = TimeSpan.FromSeconds(5);

    /// <summary>How long accepted calls can run after the listener closes.</summary>
    [Range(typeof(TimeSpan), "00:00:01", "00:05:00")]
    public TimeSpan InFlightTimeout { get; init; } = TimeSpan.FromSeconds(15);
}
