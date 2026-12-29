namespace Orders.Worker.Core.Messaging;

/// <summary>One delivery of a message. The broker adapter supplies the two ways to settle it.</summary>
public abstract class Delivery(ReadOnlyMemory<byte> body)
{
    public ReadOnlyMemory<byte> Body { get; } = body;

    /// <summary>Removes the message. Call it only after the result is durable.</summary>
    public abstract Task AcknowledgeAsync(CancellationToken cancellationToken);

    /// <summary>Gives the message back. The broker delivers it again after <paramref name="delay"/>.</summary>
    public abstract Task ReturnAsync(TimeSpan delay, CancellationToken cancellationToken);
}
