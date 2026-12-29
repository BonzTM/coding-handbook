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

    /// <summary>How long /readyz returns 503 while the listener still accepts requests.</summary>
    [Range(typeof(TimeSpan), "00:00:00", "00:01:00")]
    public TimeSpan DrainDelay { get; init; } = TimeSpan.FromSeconds(5);

    /// <summary>How long accepted work can run after the listener closes.</summary>
    [Range(typeof(TimeSpan), "00:00:01", "00:05:00")]
    public TimeSpan InFlightTimeout { get; init; } = TimeSpan.FromSeconds(15);
}
