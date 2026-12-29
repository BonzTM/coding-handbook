namespace Orders.Infrastructure.Data.Idempotency;

/// <summary>The stored response of one completed idempotent write.</summary>
public sealed class IdempotencyRecord
{
    public required string TenantId { get; init; }

    public required string Subject { get; init; }

    public required string Operation { get; init; }

    public required string Key { get; init; }

    /// <summary>SHA-256 of the request, in hex. It detects a key that is reused for another request.</summary>
    public required string Fingerprint { get; init; }

    public required int StatusCode { get; init; }

    public required string ContentType { get; init; }

    // EF Core maps bytea to byte[]. This row never leaves Infrastructure.
#pragma warning disable CA1819 // Properties should not return arrays
    public required byte[] Body { get; init; }
#pragma warning restore CA1819

    public string? Location { get; init; }

    public required DateTimeOffset CreatedAt { get; init; }
}
