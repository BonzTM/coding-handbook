using Orders.Worker.Core.Messaging;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// One received event. The key makes a duplicate visible, and
/// <see cref="ProcessedAt"/> says whether the change is committed.
/// </summary>
public sealed class InboxMessage
{
    public required string Source { get; init; }

    public required string EventId { get; init; }

    /// <summary>Attempts that began. An attempt that an outage ended does not count.</summary>
    public required int Attempts { get; init; }

    public required DateTimeOffset ReceivedAt { get; init; }

    public DateTimeOffset? ProcessedAt { get; init; }
}

/// <summary>One event that waits for the relay, or that the relay sent.</summary>
public sealed class OutboxMessage
{
    /// <summary>The database assigns it. The relay publishes in this order.</summary>
    public long Sequence { get; init; }

    public required string EventId { get; init; }

    public required string EventType { get; init; }

    // EF Core maps bytea to byte[]. The rows never leave Infrastructure.
#pragma warning disable CA1819 // Properties should not return arrays
    public required byte[] Body { get; init; }
#pragma warning restore CA1819

    public required DateTimeOffset CreatedAt { get; init; }

    public DateTimeOffset? SentAt { get; init; }
}

/// <summary>One message that needs an operator.</summary>
public sealed class DeadLetterRecord
{
    /// <summary>SHA-256 of the body, in hex. A second write of the same message changes nothing.</summary>
    public required string Fingerprint { get; init; }

    public required DeadLetterClass Class { get; init; }

    public required string Reason { get; init; }

    public required int Attempts { get; init; }

#pragma warning disable CA1819 // Properties should not return arrays
    public required byte[] Body { get; init; }
#pragma warning restore CA1819

    public required DateTimeOffset CreatedAt { get; init; }

    public DateTimeOffset? RedrivenAt { get; init; }
}
