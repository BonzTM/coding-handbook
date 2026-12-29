using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>The result of one pass. The failure stopped the pass after <see cref="Sent"/> messages.</summary>
internal sealed record RelayResult(int Sent, Exception? Failure);

/// <summary>
/// Publishes the waiting outbox rows in order (platform/events.md, Publish). One
/// transaction holds an advisory lock for the pass, so only one relay runs at a
/// time. SELECT ... FOR UPDATE SKIP LOCKED would also prevent a double claim, but
/// two relays could then publish two events of one entity in the wrong order.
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
        var now = time.GetUtcNow();
        await db.OutboxMessages
            .Where(m => sent.Contains(m.Sequence))
            .ExecuteUpdateAsync(row => row.SetProperty(m => m.SentAt, now), cancellationToken)
            .ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return new RelayResult(sent.Count, failure);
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
