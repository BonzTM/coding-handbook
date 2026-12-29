namespace Orders.Api.Contracts;

/// <summary>One page of orders, oldest first.</summary>
internal sealed record OrderListResponse
{
    public required IReadOnlyList<OrderResponse> Items { get; init; }

    /// <summary>Send it as <c>cursor</c> for the next page. Null on the last page.</summary>
    public required string? NextCursor { get; init; }
}
