using System.Text.Json;

using Orders.Worker.Core.Events;

namespace Orders.Worker.IntegrationTests;

internal static class Events
{
    public static CloudEvent Placed(string? orderId = null)
    {
        orderId ??= Guid.CreateVersion7().ToString();
        return new CloudEvent
        {
            Id = Guid.CreateVersion7().ToString(),
            Source = "/orders",
            Type = OrderPlaced.EventType,
            Subject = orderId,
            Time = DateTimeOffset.UtcNow,
            TenantId = "tenant-1",
            Data = JsonSerializer.SerializeToElement(
                new OrderPlaced { OrderId = orderId, Total = new Money(1999, "USD") },
                EventJsonContext.Default.OrderPlaced),
        };
    }
}
