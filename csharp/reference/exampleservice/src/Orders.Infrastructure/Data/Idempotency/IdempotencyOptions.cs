using System.ComponentModel.DataAnnotations;

namespace Orders.Infrastructure.Data.Idempotency;

/// <summary>How long a key protects a write, and how often old records are deleted.</summary>
public sealed class IdempotencyOptions
{
    public const string SectionName = "Idempotency";

    /// <summary>A key that is older than this is treated as new. Keep it above every client's retry window.</summary>
    [Range(typeof(TimeSpan), "00:01:00", "30.00:00:00")]
    public TimeSpan Ttl { get; init; } = TimeSpan.FromHours(24);

    [Range(typeof(TimeSpan), "00:01:00", "1.00:00:00")]
    public TimeSpan CleanupInterval { get; init; } = TimeSpan.FromHours(1);
}
