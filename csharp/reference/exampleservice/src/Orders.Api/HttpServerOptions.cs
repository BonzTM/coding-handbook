using System.ComponentModel.DataAnnotations;

namespace Orders.Api;

/// <summary>Request limits and shutdown budgets (platform/operations.md, Deadlines).</summary>
internal sealed class HttpServerOptions
{
    public const string SectionName = "Server";

    [Range(typeof(TimeSpan), "00:00:00.100", "00:05:00")]
    public TimeSpan RequestTimeout { get; init; } = TimeSpan.FromSeconds(10);

    [Range(1_024, 32 * 1024 * 1024)]
    public long MaxRequestBodyBytes { get; init; } = 1024 * 1024;

    /// <summary>More requests in progress get 503. Size it with a load test.</summary>
    [Range(1, 100_000)]
    public int MaxConcurrentRequests { get; init; } = 200;

    /// <summary>
    /// Longer than the idle timeout of the proxy in front. A shorter one closes a
    /// connection that the proxy is about to use, and the client gets a 502.
    /// </summary>
    [Range(typeof(TimeSpan), "00:00:05", "01:00:00")]
    public TimeSpan KeepAliveTimeout { get; init; } = TimeSpan.FromSeconds(120);

    /// <summary>How long /readyz returns 503 while the listener still accepts requests.</summary>
    [Range(typeof(TimeSpan), "00:00:00", "00:01:00")]
    public TimeSpan DrainDelay { get; init; } = TimeSpan.FromSeconds(5);

    /// <summary>How long accepted work can run after the listener closes.</summary>
    [Range(typeof(TimeSpan), "00:00:01", "00:05:00")]
    public TimeSpan InFlightTimeout { get; init; } = TimeSpan.FromSeconds(15);
}
