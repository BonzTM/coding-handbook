namespace Orders.Worker.Core.Messaging;

/// <summary>
/// What the worker remembers about messages that failed. It counts the attempts
/// itself, because the counter of the broker also rises when a message comes
/// back after an outage or a restart (platform/events.md, Retry And Dead Letters).
/// </summary>
public interface IFailureStore
{
    /// <summary>
    /// False during an outage. A failure then says nothing about the message, so it
    /// is not an attempt.
    /// </summary>
    Task<bool> IsAvailableAsync(CancellationToken cancellationToken);

    /// <summary>Counts one failed attempt and returns the total for this message.</summary>
    Task<int> CountAttemptAsync(ReadOnlyMemory<byte> body, CancellationToken cancellationToken);

    /// <summary>Stores a dead letter. A failed write must throw, so that the message is not acknowledged.</summary>
    Task AddDeadLetterAsync(DeadLetter letter, CancellationToken cancellationToken);
}
