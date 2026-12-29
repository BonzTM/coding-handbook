using Orders.Core.Orders;

namespace Orders.Api.Contracts;

/// <summary>An order.</summary>
// Not the Core type, so that a refactoring cannot change the contract.
internal sealed record OrderResponse
{
    public required string Id { get; init; }

    public required string ExternalReference { get; init; }

    public required string CustomerId { get; init; }

    public required int Quantity { get; init; }

    public required MoneyResponse Total { get; init; }

    public required OrderStatus Status { get; init; }

    /// <summary>Send it back as <c>expectedVersion</c>.</summary>
    public required uint Version { get; init; }

    public required DateTimeOffset CreatedAt { get; init; }

    public required DateTimeOffset UpdatedAt { get; init; }
}
