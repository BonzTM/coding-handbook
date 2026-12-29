using Orders.Worker.Core.Events;

namespace Orders.Worker.Core.Shipments;

/// <summary>Stores the result of one event.</summary>
public interface IShipmentStore
{
    /// <summary>
    /// Stores the inbox entry, the shipment and the outgoing event in one
    /// transaction. Returns false when the event was already applied.
    /// </summary>
    /// <exception cref="RejectedEventException">Another event already created a shipment for this order.</exception>
    Task<bool> AddAsync(
        CloudEvent received, Shipment shipment, CloudEvent outgoing, CancellationToken cancellationToken);
}
