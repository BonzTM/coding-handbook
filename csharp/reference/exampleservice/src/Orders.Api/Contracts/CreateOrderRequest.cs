using System.ComponentModel.DataAnnotations;

using Orders.Core.Orders;

namespace Orders.Api.Contracts;

/// <summary>A new order.</summary>
// XML comments on wire types become descriptions in the OpenAPI document, so they
// address the client. A mandatory property is nullable with [Required], so that
// the response can name every missing field. With the C# `required` modifier, the
// serializer stops first and names none (csharp/foundations/serialization.md).
public sealed record CreateOrderRequest
{
    // PostgreSQL rejects a NUL character in text.
    private const string NoControlCharacters = @"^\P{Cc}*$";

    [Required(ErrorMessage = "required: Send your reference for the order.")]
    [MaxLength(Order.MaxReferenceLength, ErrorMessage = "too_long: The reference must have at most 64 characters.")]
    [RegularExpression(NoControlCharacters, ErrorMessage = "invalid_format: Control characters are not allowed.")]
    public string? ExternalReference { get; init; }

    [Required(ErrorMessage = "required: Send the customer.")]
    [MaxLength(Order.MaxCustomerIdLength, ErrorMessage = "too_long: The customer must have at most 64 characters.")]
    [RegularExpression(NoControlCharacters, ErrorMessage = "invalid_format: Control characters are not allowed.")]
    public string? CustomerId { get; init; }

    [Required(ErrorMessage = "required: Send the quantity.")]
    [Range(1, Order.MaxQuantity, ErrorMessage = "out_of_range: The quantity must be from 1 to 1000.")]
    public int? Quantity { get; init; }

    [Required(ErrorMessage = "required: Send the total.")]
    public MoneyRequest? Total { get; init; }
}
