using System.ComponentModel.DataAnnotations;

using Orders.Core.Orders;

namespace Orders.Api.Contracts;

/// <summary>The new quantity and status of an order.</summary>
public sealed record UpdateOrderRequest
{
    [Required(ErrorMessage = "required: Send the quantity.")]
    [Range(1, Order.MaxQuantity, ErrorMessage = "out_of_range: The quantity must be from 1 to 1000.")]
    public int? Quantity { get; init; }

    [Required(ErrorMessage = "required: Send the status.")]
    public OrderStatus? Status { get; init; }

    /// <summary>The <c>version</c> of the last read. A stale value is a 409.</summary>
    [Required(ErrorMessage = "required: Send the version that you read.")]
    public uint? ExpectedVersion { get; init; }
}
