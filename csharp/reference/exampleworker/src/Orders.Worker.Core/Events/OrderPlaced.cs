using System.ComponentModel;
using System.Text.Json;

namespace Orders.Worker.Core.Events;

/// <summary>The payload of <c>orders.order.placed.v1</c>, which this worker consumes.</summary>
[Description("""
    Published once, when an order is accepted. Order: a consumer holds the later
    events of the same subject until this one is settled.
    """)]
public sealed record OrderPlaced
{
    public const string EventType = "orders.order.placed.v1";
    public const int MaxOrderIdLength = 64;

    public required string OrderId { get; init; }

    public required Money Total { get; init; }

    /// <exception cref="InvalidEventException">The payload breaks the contract.</exception>
    public static OrderPlaced Parse(JsonElement data)
    {
        OrderPlaced? payload;
        try
        {
            payload = data.Deserialize(EventJsonContext.Default.OrderPlaced);
        }
        catch (JsonException exception)
        {
            throw new InvalidEventException("The data is not an order.", exception);
        }

        if (payload is null
            || string.IsNullOrWhiteSpace(payload.OrderId)
            || payload.OrderId.Length > MaxOrderIdLength
            || payload.OrderId.Any(char.IsControl)
            || payload.Total.AmountMinor < 0
            || payload.Total.Currency.Length != 3)
        {
            throw new InvalidEventException("The data has a missing or invalid property.");
        }

        return payload;
    }
}

/// <summary>An amount in the minor unit of an ISO 4217 currency.</summary>
public sealed record Money(long AmountMinor, string Currency);
