using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// The result of one pass. The failure stopped the pass after <see cref="Sent"/>
/// messages. <see cref="IsRowMoved"/> is true when the refused row is out of the way.
/// </summary>
internal sealed record RelayResult(int Sent, Exception? Failure, bool IsRowMoved = false);

/// <summary>
/// Publishes the waiting outbox rows in order (platform/events.md, Publish). One
/// transaction holds an advisory lock for the pass, so only one relay runs at a
/// time. SELECT ... FOR UPDATE SKIP LOCKED would also prevent a double claim, but
/// two relays could then publish two events of one entity in the wrong order. No
/// request waits for the lock, and the caller bounds the pass, so the publish may
/// happen inside the transaction.
/// </summary>
internal sealed class OutboxRelay(WorkerDbContext db, IEventPublisher publisher, TimeProvider time)
{
    public const int BatchSize = 100;

    /// <summary>
    /// A crash after a publish and before the commit publishes the row again. The
    /// inbox of the consumer handles that.
    /// </summary>
    public Task<RelayResult> PublishPendingAsync(CancellationToken cancellationToken)
        => db.Database.CreateExecutionStrategy().ExecuteAsync(PublishBatchAsync, cancellationToken);

    private async Task<RelayResult> PublishBatchAsync(CancellationToken cancellationToken)
    {
        await using var transaction = await db.Database.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        bool isLeader = await db.Database
            .SqlQuery<bool>($"""SELECT pg_try_advisory_xact_lock(hashtextextended('outbox-relay', 0)) AS "Value" """)
            .SingleAsync(cancellationToken)
            .ConfigureAwait(false);
        if (!isLeader)
        {
            return new RelayResult(0, null);
        }

        var pending = await db.OutboxMessages
            .Where(m => m.SentAt == null)
            .OrderBy(m => m.Sequence)
            .Take(BatchSize)
            .ToListAsync(cancellationToken)
            .ConfigureAwait(false);
        var (sent, failure) = await PublishInOrderAsync(pending, cancellationToken).ConfigureAwait(false);
        bool isMoved = failure is EventRefusedException
            && await CountRefusalAsync(pending[sent.Count], failure, cancellationToken).ConfigureAwait(false);
        var now = time.GetUtcNow();
        await db.OutboxMessages
            .Where(m => sent.Contains(m.Sequence))
            .ExecuteUpdateAsync(row => row.SetProperty(m => m.SentAt, now), cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return new RelayResult(sent.Count, failure, isMoved);
    }

    /// <summary>
    /// A row that the broker refuses five times would block every row behind it. It
    /// becomes a dead letter. A broker that does not answer counts nothing.
    /// </summary>
    private async Task<bool> CountRefusalAsync(
        OutboxMessage message, Exception refusal, CancellationToken cancellationToken)
    {
        int refusals = message.Refusals + 1;
        var row = db.OutboxMessages.Where(m => m.Sequence == message.Sequence);
        if (refusals < RetryPolicy.MaxAttempts)
        {
            await row.ExecuteUpdateAsync(set => set.SetProperty(m => m.Refusals, refusals), cancellationToken)
                .ConfigureAwait(false);
            return false;
        }

        var letter = new DeadLetter(DeadLetterClass.Exhausted, refusal.Message, refusals, message.Body);
        await db.AddDeadLetterAsync(DeadLetterRecord.Outbox, letter, time.GetUtcNow(), cancellationToken)
            .ConfigureAwait(false);
        await row.ExecuteDeleteAsync(cancellationToken).ConfigureAwait(false);
        return true;
    }

    /// <summary>Stops at the first failure, because a later event must not overtake.</summary>
    private async Task<(List<long> Sent, Exception? Failure)> PublishInOrderAsync(
        List<OutboxMessage> pending, CancellationToken cancellationToken)
    {
        var sent = new List<long>(pending.Count);
        foreach (var message in pending)
        {
            try
            {
                await publisher.PublishAsync(message.EventId, message.EventType, message.Body, cancellationToken)
                    .ConfigureAwait(false);
            }
#pragma warning disable CA1031 // The caller reports it, after the rows that were sent are marked.
            catch (Exception exception) when (!cancellationToken.IsCancellationRequested)
#pragma warning restore CA1031
            {
                return (sent, exception);
            }

            sent.Add(message.Sequence);
        }

        return (sent, null);
    }
}
