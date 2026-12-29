using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// Handles stored dead letters again (`--redrive`). It applies a received event
/// here and does not publish it, because the other consumers already have it. An
/// event that the broker refused goes back to the outbox. The inboxes make a second
/// run safe.
/// </summary>
internal sealed class DeadLetterRedriver(
    WorkerDbContext db, ConsumerName consumer, ShipmentRequester requester, TimeProvider time)
{
    /// <summary>Returns how many were applied and how many still fail. A failed one keeps its record.</summary>
    public async Task<(int Applied, int Failed)> RedriveAsync(
        DeadLetterClass deadLetterClass, CancellationToken cancellationToken)
    {
        var keys = await db.DeadLetters
            .Where(d => d.Class == deadLetterClass && d.RedrivenAt == null)
            .Where(d => d.Queue == consumer.Value || d.Queue == DeadLetterRecord.Outbox)
            .OrderBy(d => d.CreatedAt)
            .Select(d => new { d.Queue, d.Fingerprint })
            .ToListAsync(cancellationToken)
            .ConfigureAwait(false);
        int applied = 0;
        foreach (var key in keys)
        {
            applied += await TryApplyAsync(key.Queue, key.Fingerprint, cancellationToken).ConfigureAwait(false) ? 1 : 0;
        }

        return (applied, keys.Count - applied);
    }

    private async Task<bool> TryApplyAsync(string queue, string fingerprint, CancellationToken cancellationToken)
    {
        var letters = db.DeadLetters.Where(d => d.Queue == queue && d.Fingerprint == fingerprint);
        var letter = await letters.SingleAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            var stored = CloudEvent.Parse(letter.Body);
            await (queue == DeadLetterRecord.Outbox
                ? ReturnToOutboxAsync(stored, letter.Body, cancellationToken)
                : requester.HandleAsync(stored, cancellationToken)).ConfigureAwait(false);
        }
        catch (Exception exception) when (exception is InvalidEventException or RejectedEventException)
        {
            return false;
        }

        var now = time.GetUtcNow();
        await letters
            .ExecuteUpdateAsync(row => row.SetProperty(d => d.RedrivenAt, now), cancellationToken)
            .ConfigureAwait(false);
        return true;
    }

    private async Task ReturnToOutboxAsync(CloudEvent stored, byte[] body, CancellationToken cancellationToken)
    {
        db.OutboxMessages.Add(new OutboxMessage
        {
            EventId = stored.Id,
            EventType = stored.Type,
            Body = body,
            CreatedAt = time.GetUtcNow(),
        });
        await db.SaveChangesAsync(cancellationToken).ConfigureAwait(false);
    }
}
