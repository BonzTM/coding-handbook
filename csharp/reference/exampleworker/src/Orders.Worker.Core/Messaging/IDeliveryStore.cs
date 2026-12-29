using Orders.Worker.Core.Events;

namespace Orders.Worker.Core.Messaging;

/// <summary>
/// What the worker remembers about deliveries (platform/events.md, Retry And Dead
/// Letters). It counts the attempts itself, because the counter of the broker also
/// rises when a message comes back after an outage.
/// </summary>
public interface IDeliveryStore
{
    /// <summary>False during an outage. A failure then says nothing about the message.</summary>
    Task<bool> IsAvailableAsync(CancellationToken cancellationToken);

    /// <summary>
    /// Counts an attempt before the work, so that a message that kills the process
    /// is counted too. Returns the number of this attempt, or 0 when the event was
    /// already applied.
    /// </summary>
    Task<int> BeginAttemptAsync(CloudEvent received, CancellationToken cancellationToken);

    /// <summary>Removes the count of an attempt that an outage ended.</summary>
    Task TakeBackAttemptAsync(CloudEvent received, CancellationToken cancellationToken);

    /// <summary>Stores a dead letter. A failed write must throw, so that the message is not acknowledged.</summary>
    Task AddDeadLetterAsync(DeadLetter letter, CancellationToken cancellationToken);
}
