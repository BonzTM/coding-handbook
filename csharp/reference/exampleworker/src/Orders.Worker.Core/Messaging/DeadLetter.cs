namespace Orders.Worker.Core.Messaging;

/// <summary>Why a message stopped (platform/events.md, Retry And Dead Letters).</summary>
public enum DeadLetterClass
{
    Unknown = 0,

    /// <summary>It cannot be parsed or validated.</summary>
    Invalid = 1,

    /// <summary>A domain rule rejects it.</summary>
    Permanent = 2,

    /// <summary>No attempts are left.</summary>
    Exhausted = 3,
}

/// <summary>A message that needs an operator.</summary>
public sealed record DeadLetter(DeadLetterClass Class, string Reason, int Attempts, ReadOnlyMemory<byte> Body);

/// <summary>Durable storage of dead letters. A failed write must throw, so that the message is not acknowledged.</summary>
public interface IDeadLetterStore
{
    Task AddAsync(DeadLetter letter, CancellationToken cancellationToken);
}
