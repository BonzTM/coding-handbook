using Orders.Core.Orders;

namespace Orders.Api.Contracts;

/// <summary>
/// The one place where wire and domain types meet. Validation already ran, so a
/// missing value here is a wiring bug.
/// </summary>
internal static class OrderMappings
{
    public static NewOrder ToDomain(this CreateOrderRequest request) => new(
        request.ExternalReference!,
        request.CustomerId!,
        request.Quantity!.Value,
        new Money(request.Total!.AmountMinor!.Value, request.Total.Currency!));

    public static OrderResponse ToResponse(this Order order) => new()
    {
        Id = order.Id.ToString(),
        ExternalReference = order.ExternalReference,
        CustomerId = order.CustomerId,
        Quantity = order.Quantity,
        Total = new MoneyResponse(order.Total.AmountMinor, order.Total.Currency),
        Status = order.Status,
        Version = order.Version,
        CreatedAt = order.CreatedAt,
        UpdatedAt = order.UpdatedAt,
    };

    public static OrderListResponse ToResponse(this OrderPage page) => new()
    {
        Items = [.. page.Items.Select(ToResponse)],
        NextCursor = page.NextCursor,
    };
}
