using System.Text.Json;
using System.Text.Json.Serialization;

using Orders.Core.Orders;

namespace Orders.Api.Json;

/// <summary>
/// Reads and writes the published lowercase names. JsonStringEnumConverter also
/// accepts numbers and any case, which would widen the contract.
/// </summary>
internal sealed class OrderStatusConverter : JsonConverter<OrderStatus>
{
    public override OrderStatus Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
    {
        if (reader.TokenType != JsonTokenType.String)
        {
            throw new JsonException();
        }

        // The error translator reads the code from the message.
        return OrderStatusNames.TryParse(reader.GetString(), out var status)
            ? status
            : throw new JsonException("not_allowed: The status is not one of the documented values.");
    }

    public override void Write(Utf8JsonWriter writer, OrderStatus value, JsonSerializerOptions options)
    {
        ArgumentNullException.ThrowIfNull(writer);
        writer.WriteStringValue(value.ToName());
    }
}
