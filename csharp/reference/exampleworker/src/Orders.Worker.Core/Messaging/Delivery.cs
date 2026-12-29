namespace Orders.Worker.Core.Messaging;

/// <summary>One delivery of a message. The broker adapter supplies the two ways to settle it.</summary>
public abstract class Delivery(ReadOnlyMemory<byte> body, int attempt)
{
    public ReadOnlyMemory<byte> Body { get; } = body;

    /// <summary>1 for the first delivery. The broker counts, so the number survives a restart.</summary>
    public int Attempt { get; } = attempt;

    /// <summary>Removes the message. Call it only after the result is durable.</summary>
    public abstract Task AcknowledgeAsync(CancellationToken cancellationToken);

    /// <summary>Asks the broker to deliver the message again after <paramref name="delay"/>.</summary>
    public abstract Task RetryAsync(TimeSpan delay, CancellationToken cancellationToken);
}
