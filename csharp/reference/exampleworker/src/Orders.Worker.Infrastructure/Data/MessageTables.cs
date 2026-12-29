using Orders.Worker.Core.Messaging;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// One received event of one consumer. The key makes a duplicate visible, and
/// <see cref="ProcessedAt"/> says whether the change is committed.
/// </summary>
public sealed class InboxMessage
{
    /// <summary>Without it, a second consumer in this database would lose the event.</summary>
    public required string Consumer { get; init; }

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

    /// <summary>For the broker. A redriven row has a new one, or the broker would drop it as a duplicate.</summary>
    public required string MessageId { get; init; }

    // EF Core maps bytea to byte[]. The rows never leave Infrastructure.
#pragma warning disable CA1819 // Properties should not return arrays
    public required byte[] Body { get; init; }
#pragma warning restore CA1819

    public required DateTimeOffset CreatedAt { get; init; }

    /// <summary>How often the broker answered and refused this row.</summary>
    public int Refusals { get; init; }

    public DateTimeOffset? SentAt { get; init; }
}

/// <summary>One message that needs an operator.</summary>
public sealed class DeadLetterRecord
{
    /// <summary>The value of <see cref="Queue"/> for an event that the broker refused.</summary>
    public const string Outbox = "outbox";

    /// <summary>The consumer that could not apply the message, or <see cref="Outbox"/>.</summary>
    public required string Queue { get; init; }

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
