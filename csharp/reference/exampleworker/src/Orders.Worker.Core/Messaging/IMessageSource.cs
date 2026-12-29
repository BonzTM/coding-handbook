namespace Orders.Worker.Core.Messaging;

/// <summary>The inbound side of the broker. Delivery is at least once.</summary>
public interface IMessageSource
{
    /// <summary>
    /// Yields one delivery at a time and takes the next one only when the caller
    /// asks for it. A stopping worker therefore holds no unprocessed messages.
    /// </summary>
    IAsyncEnumerable<Delivery> ReadAllAsync(CancellationToken cancellationToken);

    /// <summary>The number of messages that wait for this consumer.</summary>
    Task<long> CountPendingAsync(CancellationToken cancellationToken);
}
