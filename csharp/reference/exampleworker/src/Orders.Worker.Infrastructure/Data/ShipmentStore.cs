using Microsoft.EntityFrameworkCore;

using Npgsql;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Shipments;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// The inbox entry, the change and the outgoing event in one transaction
/// (platform/events.md, Consume). There is no moment when a crash can keep one of
/// them and lose another.
/// </summary>
internal sealed class ShipmentStore(WorkerDbContext db, ConsumerName consumer, TimeProvider time) : IShipmentStore
{
    public Task<bool> AddAsync(
        CloudEvent received, Shipment shipment, CloudEvent outgoing, CancellationToken cancellationToken)
        => db.Database.CurrentTransaction is null
            ? db.Database.CreateExecutionStrategy().ExecuteAsync(
                token => AddOnceAsync(received, shipment, outgoing, token), cancellationToken)
            : AddInTransactionAsync(received, shipment, outgoing, cancellationToken); // a redrive owns it

    /// <summary>
    /// One try. When a commit succeeded but its answer was lost, the next try finds
    /// the processed inbox entry and reports a duplicate, which is correct.
    /// </summary>
    private async Task<bool> AddOnceAsync(
        CloudEvent received, Shipment shipment, CloudEvent outgoing, CancellationToken cancellationToken)
    {
        db.ChangeTracker.Clear();
        await using var transaction = await db.Database.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        bool isNew = await AddInTransactionAsync(received, shipment, outgoing, cancellationToken).ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return isNew;
    }

    private async Task<bool> AddInTransactionAsync(
        CloudEvent received, Shipment shipment, CloudEvent outgoing, CancellationToken cancellationToken)
    {
        if (!await TryMarkProcessedAsync(received, cancellationToken).ConfigureAwait(false))
        {
            return false;
        }

        db.Shipments.Add(shipment);
        db.OutboxMessages.Add(new OutboxMessage
        {
            EventId = outgoing.Id,
            EventType = outgoing.Type,
            MessageId = outgoing.Id,
            Body = outgoing.ToJson(),
            CreatedAt = outgoing.Time,
        });
        try
        {
            await db.SaveChangesAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (DbUpdateException exception)
            when (exception.InnerException is PostgresException { SqlState: PostgresErrorCodes.UniqueViolation })
        {
            throw new RejectedEventException("The order already has a shipment.");
        }

        return true;
    }

    /// <summary>
    /// False for a duplicate. The row lock makes a parallel duplicate wait here until
    /// the first transaction ends. A redriven event can be older than its inbox
    /// entry, so the statement also creates one.
    /// </summary>
    private async Task<bool> TryMarkProcessedAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        var now = time.GetUtcNow();
        int rows = await db.Database.ExecuteSqlAsync(
            $"""
            INSERT INTO inbox_messages (consumer, source, event_id, attempts, received_at, processed_at)
            VALUES ({consumer.Value}, {received.Source}, {received.Id}, 1, {now}, {now})
            ON CONFLICT (consumer, source, event_id) DO UPDATE SET processed_at = excluded.processed_at
            WHERE inbox_messages.processed_at IS NULL
            """,
            cancellationToken).ConfigureAwait(false);
        return rows == 1;
    }
}
