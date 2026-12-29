namespace Orders.Worker.Core.Events;

/// <summary>The payload of <c>fulfillment.shipment.requested.v1</c>, which this worker publishes.</summary>
public sealed record ShipmentRequested(string ShipmentId, string OrderId)
{
    public const string EventType = "fulfillment.shipment.requested.v1";
}
