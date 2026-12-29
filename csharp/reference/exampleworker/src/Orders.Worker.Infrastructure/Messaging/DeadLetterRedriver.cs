using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// Handles stored dead letters again (`--redrive`), oldest first and each in its own
/// transaction (platform/events.md, Retry And Dead Letters). It applies a received
/// event here and does not publish it, because the other consumers already have it.
/// Only the inbox row of this consumer changes. An event that the broker refused
/// goes back to the outbox.
/// </summary>
internal sealed partial class DeadLetterRedriver(
    WorkerDbContext db,
    DatabasePing database,
    ConsumerName consumer,
    ShipmentRequester requester,
    TimeProvider time,
    ILogger<DeadLetterRedriver> logger)
{
    /// <summary>
    /// Returns how many were applied and how many still fail. A failed one keeps its
    /// record and does not stop the later ones, or one broken event would block them
    /// in every run. An outage stops the run.
    /// </summary>
    public async Task<(int Applied, int Failed)> RedriveAsync(
        DeadLetterClass deadLetterClass, CancellationToken cancellationToken)
    {
        var letters = await db.DeadLetters
            .Where(d => d.Class == deadLetterClass && d.RedrivenAt == null)
            .Where(d => d.Queue == consumer.Value || d.Queue == DeadLetterRecord.Outbox)
            .OrderBy(d => d.CreatedAt).ThenBy(d => d.Fingerprint)
            .Select(d => new { d.Queue, d.Fingerprint })
            .ToListAsync(cancellationToken)
            .ConfigureAwait(false);
        int applied = 0;
        foreach (var letter in letters)
        {
            try
            {
                await db.Database.CreateExecutionStrategy().ExecuteAsync(
                    token => RedriveOneAsync(letter.Queue, letter.Fingerprint, token), cancellationToken)
                    .ConfigureAwait(false);
                applied++;
            }
            catch (Exception exception) when (exception is not OperationCanceledException)
            {
                if (!await database.AnswersAsync(cancellationToken).ConfigureAwait(false))
                {
                    throw;
                }

                LogFailed(exception, letter.Queue, letter.Fingerprint);
            }
        }

        return (applied, letters.Count - applied);
    }

    /// <summary>The effect and the mark commit together, so a second run repeats nothing and loses nothing.</summary>
    private async Task RedriveOneAsync(string queue, string fingerprint, CancellationToken cancellationToken)
    {
        db.ChangeTracker.Clear();
        await using var transaction = await db.Database.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        var rows = db.DeadLetters.Where(d => d.Queue == queue && d.Fingerprint == fingerprint);
        var letter = await rows.SingleAsync(cancellationToken).ConfigureAwait(false);
        var stored = CloudEvent.Parse(letter.Body);
        if (queue == DeadLetterRecord.Outbox)
        {
            await ReturnToOutboxAsync(stored, letter.Body, cancellationToken).ConfigureAwait(false);
        }
        else
        {
            await requester.HandleAsync(stored, cancellationToken).ConfigureAwait(false);
        }

        var now = time.GetUtcNow();
        await rows.ExecuteUpdateAsync(row => row.SetProperty(d => d.RedrivenAt, now), cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    private async Task ReturnToOutboxAsync(CloudEvent stored, byte[] body, CancellationToken cancellationToken)
    {
        db.OutboxMessages.Add(new OutboxMessage
        {
            EventId = stored.Id,
            EventType = stored.Type,
            MessageId = Guid.CreateVersion7().ToString(),
            Body = body,
            CreatedAt = time.GetUtcNow(),
        });
        await db.SaveChangesAsync(cancellationToken).ConfigureAwait(false);
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "dead letter still fails")]
    private partial void LogFailed(Exception exception, string queue, string fingerprint);
}
