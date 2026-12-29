namespace Orders.Worker.Core.Messaging;

/// <summary>The outbound side of the broker. Only the outbox relay calls it.</summary>
public interface IEventPublisher
{
    /// <summary>Returns when the broker has stored the message, and throws when it has not.</summary>
    /// <param name="eventId">The CloudEvents ID. The broker uses it to drop a quick duplicate.</param>
    /// <param name="eventType">The CloudEvents type.</param>
    /// <param name="body">The complete envelope.</param>
    /// <param name="cancellationToken">Bounds the wait for the broker.</param>
    Task PublishAsync(string eventId, string eventType, ReadOnlyMemory<byte> body, CancellationToken cancellationToken);
}
