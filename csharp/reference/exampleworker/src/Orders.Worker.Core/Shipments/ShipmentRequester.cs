using System.Diagnostics;
using System.Text.Json;

using Orders.Worker.Core.Events;

namespace Orders.Worker.Core.Shipments;

/// <summary>The use case: a placed order needs one shipment.</summary>
public sealed class ShipmentRequester(IShipmentStore store, TimeProvider time)
{
    public const string EventSource = "/orders-worker";

    /// <summary>Returns the new shipment, or null for a duplicate.</summary>
    /// <exception cref="InvalidEventException">The event is not a valid placed order.</exception>
    /// <exception cref="RejectedEventException">The order already has a shipment.</exception>
    public async Task<Shipment?> HandleAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(received);
        if (received.Type != OrderPlaced.EventType)
        {
            throw new InvalidEventException("This consumer does not know the event type.");
        }

        var order = OrderPlaced.Parse(received.Data);
        var shipment = new Shipment(Guid.CreateVersion7(), received.TenantId, order.OrderId, time.GetUtcNow());
        bool isNew = await store.AddAsync(received, shipment, ToEvent(shipment), cancellationToken).ConfigureAwait(false);
        return isNew ? shipment : null;
    }

    private static CloudEvent ToEvent(Shipment shipment) => new()
    {
        Id = Guid.CreateVersion7().ToString(),
        Source = EventSource,
        Type = ShipmentRequested.EventType,
        Subject = shipment.Id.ToString(),
        Time = shipment.CreatedAt,
        TraceParent = Activity.Current?.Id,
        TenantId = shipment.TenantId,
        Data = JsonSerializer.SerializeToElement(
            new ShipmentRequested(shipment.Id.ToString(), shipment.OrderId),
            EventJsonContext.Default.ShipmentRequested),
    };
}
