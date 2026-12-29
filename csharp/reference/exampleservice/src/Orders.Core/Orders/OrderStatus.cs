namespace Orders.Core.Orders;

/// <summary>
/// Order lifecycle states. The values are pinned and <c>Unknown = 0</c> is
/// reserved, so a defaulted value is never a real state
/// (csharp/foundations/data-modeling.md).
/// </summary>
public enum OrderStatus
{
    Unknown = 0,
    Pending = 1,
    Confirmed = 2,
    Shipped = 3,
    Cancelled = 4,
}

/// <summary>
/// The one table of names. JSON and the database both use it, so the two never
/// differ and a renamed member cannot change a stored or published value.
/// </summary>
public static class OrderStatusNames
{
    public static string ToName(this OrderStatus status) => status switch
    {
        OrderStatus.Pending => "pending",
        OrderStatus.Confirmed => "confirmed",
        OrderStatus.Shipped => "shipped",
        OrderStatus.Cancelled => "cancelled",
        _ => throw new ArgumentOutOfRangeException(nameof(status), status, "The status has no name."),
    };

    /// <summary>False for an unknown name, a different case or a number.</summary>
    public static bool TryParse(string? name, out OrderStatus status)
    {
        status = name switch
        {
            "pending" => OrderStatus.Pending,
            "confirmed" => OrderStatus.Confirmed,
            "shipped" => OrderStatus.Shipped,
            "cancelled" => OrderStatus.Cancelled,
            _ => OrderStatus.Unknown,
        };
        return status is not OrderStatus.Unknown;
    }
}
