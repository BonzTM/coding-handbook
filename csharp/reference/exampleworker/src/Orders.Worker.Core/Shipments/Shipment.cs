namespace Orders.Worker.Core.Shipments;

/// <summary>A request to ship one order. An order has at most one shipment.</summary>
public sealed record Shipment(Guid Id, string TenantId, string OrderId, DateTimeOffset CreatedAt);
