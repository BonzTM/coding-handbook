namespace Orders.Core.Orders;

/// <summary>
/// List parameters. A larger page size is clamped. The transport rejects a size
/// below 1 (platform/http-contract.md, Lists).
/// </summary>
public sealed record OrderListQuery
{
    public const int DefaultPageSize = 20;
    public const int MaxPageSize = 100;

    public OrderListQuery(int? requestedPageSize, OrderCursor? cursor)
    {
        PageSize = Clamp(requestedPageSize);
        Cursor = cursor;
    }

    public int PageSize { get; }

    public OrderCursor? Cursor { get; }

    private static int Clamp(int? requested)
    {
        int size = requested ?? DefaultPageSize;
        ArgumentOutOfRangeException.ThrowIfLessThan(size, 1, nameof(requested));
        return Math.Min(size, MaxPageSize);
    }
}
