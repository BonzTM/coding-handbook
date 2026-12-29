using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// Applies stored dead letters again (`--redrive`). It does not publish them,
/// because the other consumers of the event already have it. The inbox makes a
/// second run safe.
/// </summary>
internal sealed class DeadLetterRedriver(WorkerDbContext db, ShipmentRequester requester, TimeProvider time)
{
    /// <summary>Returns how many were applied and how many still fail. A failed one keeps its record.</summary>
    public async Task<(int Applied, int Failed)> RedriveAsync(
        DeadLetterClass deadLetterClass, CancellationToken cancellationToken)
    {
        var fingerprints = await db.DeadLetters
            .Where(d => d.Class == deadLetterClass && d.RedrivenAt == null)
            .OrderBy(d => d.CreatedAt)
            .Select(d => d.Fingerprint)
            .ToListAsync(cancellationToken)
            .ConfigureAwait(false);
        int applied = 0;
        foreach (string fingerprint in fingerprints)
        {
            applied += await TryApplyAsync(fingerprint, cancellationToken).ConfigureAwait(false) ? 1 : 0;
        }

        return (applied, fingerprints.Count - applied);
    }

    private async Task<bool> TryApplyAsync(string fingerprint, CancellationToken cancellationToken)
    {
        var letters = db.DeadLetters.Where(d => d.Fingerprint == fingerprint);
        var letter = await letters.SingleAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            await requester.HandleAsync(CloudEvent.Parse(letter.Body), cancellationToken).ConfigureAwait(false);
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
}
