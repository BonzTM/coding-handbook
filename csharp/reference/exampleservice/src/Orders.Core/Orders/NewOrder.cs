namespace Orders.Core.Orders;

/// <summary>The input of <see cref="OrderService.CreateAsync"/>.</summary>
public sealed record NewOrder(string ExternalReference, string CustomerId, int Quantity, Money Total);
