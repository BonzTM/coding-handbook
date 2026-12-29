namespace Orders.Worker.Core.Messaging;

/// <summary>The outbound side of the broker. Only the outbox relay calls it.</summary>
public interface IEventPublisher
{
    /// <summary>
    /// Returns when the broker has stored the message. Throws
    /// <see cref="EventRefusedException"/> when the broker answers and does not take
    /// this event, and any other exception when the broker does not work.
    /// </summary>
    /// <param name="eventId">The CloudEvents ID. The broker uses it to drop a quick duplicate.</param>
    /// <param name="eventType">The CloudEvents type.</param>
    /// <param name="body">The complete envelope.</param>
    /// <param name="cancellationToken">Bounds the wait for the broker.</param>
    Task PublishAsync(string eventId, string eventType, ReadOnlyMemory<byte> body, CancellationToken cancellationToken);
}

/// <summary>The broker works and refuses this event, for example because it is too large.</summary>
public sealed class EventRefusedException(string message, Exception? innerException = null)
    : Exception(message, innerException);
