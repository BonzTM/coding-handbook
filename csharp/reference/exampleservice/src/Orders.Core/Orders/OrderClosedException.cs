namespace Orders.Core.Orders;

/// <summary>A shipped or cancelled order cannot change. Transport maps it to 422.</summary>
public sealed class OrderClosedException(OrderId orderId, OrderStatus status)
    : Exception($"Order {orderId} is {status.ToName()} and cannot change.")
{
    public OrderId OrderId { get; } = orderId;

    public OrderStatus Status { get; } = status;
}
