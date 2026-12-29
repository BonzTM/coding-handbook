using System.ComponentModel;

namespace Orders.Worker.Core.Events;

/// <summary>The payload of <c>fulfillment.shipment.requested.v1</c>, which this worker publishes.</summary>
[Description("""
    Published once for each shipment. Order: no other event has the same subject, so
    a consumer needs no rule.
    """)]
public sealed record ShipmentRequested(string ShipmentId, string OrderId)
{
    public const string EventType = "fulfillment.shipment.requested.v1";
}
