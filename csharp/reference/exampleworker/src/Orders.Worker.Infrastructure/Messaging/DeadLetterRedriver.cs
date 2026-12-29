using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// The result of one run. <see cref="Remaining"/> names each letter that stayed.
/// <see cref="IsStopped"/> is true when an outage ended the run early.
/// </summary>
public sealed record RedriveResult(int Applied, IReadOnlyList<string> Remaining, bool IsStopped);

/// <summary>
/// Handles stored dead letters again (`--redrive`), one at a time and oldest first
/// (platform/events.md, Retry And Dead Letters). It applies a received event here and
/// does not publish it, because the other consumers already have it. Only the inbox
/// row of this consumer changes. An event that the broker refused goes to the broker,
/// so the operator sees at once whether the broker takes it now.
/// </summary>
internal sealed partial class DeadLetterRedriver(
    WorkerDbContext db,
    DatabasePing database,
    IEventPublisher publisher,
    ConsumerName consumer,
    ShipmentRequester requester,
    TimeProvider time,
    ILogger<DeadLetterRedriver> logger)
{
    private static readonly TimeSpan _brokerTimeout = TimeSpan.FromSeconds(5);

    /// <summary>
    /// A letter that still fails keeps its record and does not stop the later ones, or
    /// one broken event would block them in every run. Only an outage stops the run.
    /// </summary>
    public async Task<RedriveResult> RedriveAsync(DeadLetterClass deadLetterClass, CancellationToken cancellationToken)
    {
        var letters = await ReadWaitingAsync(deadLetterClass, cancellationToken).ConfigureAwait(false);
        var remaining = new List<string>();
        for (int i = 0; i < letters.Count; i++)
        {
            try
            {
                await RedriveOneAsync(letters[i], cancellationToken).ConfigureAwait(false);
            }
            catch (Exception exception) when (!cancellationToken.IsCancellationRequested)
            {
                LogFailed(exception, letters[i].Queue, letters[i].Fingerprint);
                if (await IsOutageAsync(letters[i]).ConfigureAwait(false))
                {
                    int applied = i - remaining.Count;
                    return new RedriveResult(applied, [.. remaining, .. letters.Skip(i).Select(Name)], IsStopped: true);
                }

                remaining.Add(Name(letters[i]));
            }
        }

        return new RedriveResult(letters.Count - remaining.Count, remaining, IsStopped: false);
    }

    /// <summary>The key of the row. An invalid message has no event ID.</summary>
    private static string Name(LetterKey letter) => $"{letter.Queue} {letter.Fingerprint}";

    private Task<List<LetterKey>> ReadWaitingAsync(DeadLetterClass deadLetterClass, CancellationToken cancellationToken)
        => db.DeadLetters
            .Where(d => d.Class == deadLetterClass && d.RedrivenAt == null)
            .Where(d => d.Queue == consumer.Value || d.Queue == DeadLetterRecord.Outbox)
            .OrderBy(d => d.CreatedAt).ThenBy(d => d.Fingerprint)
            .Select(d => new LetterKey(d.Queue, d.Fingerprint))
            .ToListAsync(cancellationToken);

    private Task RedriveOneAsync(LetterKey letter, CancellationToken cancellationToken)
        => letter.Queue == DeadLetterRecord.Outbox
            ? PublishAsync(letter, cancellationToken)
            : db.Database.CreateExecutionStrategy().ExecuteAsync(token => ApplyAsync(letter, token), cancellationToken);

    /// <summary>
    /// The mark follows the answer of the broker. A crash between them publishes the
    /// event again, and the inboxes of the consumers handle that. The message ID is
    /// new, or the broker could drop the event as a duplicate and it would be lost.
    /// </summary>
    private async Task PublishAsync(LetterKey letter, CancellationToken cancellationToken)
    {
        byte[] body = await Row(letter).Select(d => d.Body).SingleAsync(cancellationToken).ConfigureAwait(false);
        using var timeout = new CancellationTokenSource(_brokerTimeout, time);
        using var either = CancellationTokenSource.CreateLinkedTokenSource(timeout.Token, cancellationToken);
        await publisher.PublishAsync(
            Guid.CreateVersion7().ToString(), CloudEvent.Parse(body).Type, body, either.Token).ConfigureAwait(false);
        await MarkAsync(letter, cancellationToken).ConfigureAwait(false);
    }

    /// <summary>The effect and the mark commit together, so a second run repeats nothing and loses nothing.</summary>
    private async Task ApplyAsync(LetterKey letter, CancellationToken cancellationToken)
    {
        db.ChangeTracker.Clear();
        await using var transaction = await db.Database.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        byte[] body = await Row(letter).Select(d => d.Body).SingleAsync(cancellationToken).ConfigureAwait(false);
        await requester.HandleAsync(CloudEvent.Parse(body), cancellationToken).ConfigureAwait(false);
        await MarkAsync(letter, cancellationToken).ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
    }

    private async Task MarkAsync(LetterKey letter, CancellationToken cancellationToken)
    {
        var now = time.GetUtcNow();
        await Row(letter).ExecuteUpdateAsync(row => row.SetProperty(d => d.RedrivenAt, now), cancellationToken)
            .ConfigureAwait(false);
    }

    private IQueryable<DeadLetterRecord> Row(LetterKey letter)
        => db.DeadLetters.Where(d => d.Queue == letter.Queue && d.Fingerprint == letter.Fingerprint);

    /// <summary>The exception alone cannot tell whether this letter or a dependency failed.</summary>
    private async Task<bool> IsOutageAsync(LetterKey letter)
    {
        using var timeout = new CancellationTokenSource(_brokerTimeout, time);
        try
        {
            return !await database.AnswersAsync(timeout.Token).ConfigureAwait(false)
                || (letter.Queue == DeadLetterRecord.Outbox
                    && !await publisher.IsReachableAsync(timeout.Token).ConfigureAwait(false));
        }
#pragma warning disable CA1031 // A check that fails is an answer.
        catch (Exception)
#pragma warning restore CA1031
        {
            return true;
        }
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "dead letter still fails")]
    private partial void LogFailed(Exception exception, string queue, string fingerprint);

    private sealed record LetterKey(string Queue, string Fingerprint);
}
