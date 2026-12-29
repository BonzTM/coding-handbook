namespace Orders.Worker.Core.Messaging;

/// <summary>The inbound side of the broker. Delivery is at least once.</summary>
public interface IMessageSource
{
    /// <summary>
    /// Yields one delivery at a time and takes the next one only when the caller
    /// asks for it. A stopping or paused worker therefore holds no message.
    /// </summary>
    IAsyncEnumerable<Delivery> ReadAllAsync(CancellationToken cancellationToken);

    Task<Backlog> MeasureAsync(CancellationToken cancellationToken);
}

/// <summary>What waits for this consumer, and since when.</summary>
public sealed record Backlog(long Messages, DateTimeOffset? Oldest);
