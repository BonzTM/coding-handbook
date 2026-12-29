using Microsoft.EntityFrameworkCore;

using Npgsql;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Shipments;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// The inbox entry, the change and the outgoing event in one SaveChanges, which
/// is one transaction (platform/events.md, Consume). There is no moment when a
/// crash can keep one of them and lose another.
/// </summary>
internal sealed class ShipmentStore(WorkerDbContext db, TimeProvider time) : IShipmentStore
{
    public async Task<bool> AddAsync(
        CloudEvent received, Shipment shipment, CloudEvent outgoing, CancellationToken cancellationToken)
    {
        if (await IsAppliedAsync(received, cancellationToken).ConfigureAwait(false))
        {
            return false;
        }

        db.InboxMessages.Add(new InboxMessage
        {
            Source = received.Source,
            EventId = received.Id,
            ProcessedAt = time.GetUtcNow(),
        });
        db.Shipments.Add(shipment);
        db.OutboxMessages.Add(new OutboxMessage
        {
            EventId = outgoing.Id,
            EventType = outgoing.Type,
            Body = outgoing.ToJson(),
            CreatedAt = outgoing.Time,
        });
        try
        {
            await db.SaveChangesAsync(cancellationToken).ConfigureAwait(false);
            return true;
        }
        catch (DbUpdateException exception)
            when (exception.InnerException is PostgresException { SqlState: PostgresErrorCodes.UniqueViolation })
        {
            // Another replica applied the same event, or our own commit succeeded
            // and its answer was lost. Otherwise the order has another shipment.
            db.ChangeTracker.Clear();
            return await IsAppliedAsync(received, cancellationToken).ConfigureAwait(false)
                ? false
                : throw new RejectedEventException("The order already has a shipment.");
        }
    }

    private Task<bool> IsAppliedAsync(CloudEvent received, CancellationToken cancellationToken)
        => db.InboxMessages.AnyAsync(
            m => m.Source == received.Source && m.EventId == received.Id, cancellationToken);
}
