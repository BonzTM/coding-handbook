using System.Text.Json;
using System.Text.Json.Serialization;

namespace Orders.Worker.Core.Events;

/// <summary>
/// The wire types of the worker. A consumer ignores unknown members, but a
/// missing mandatory one is an error.
/// </summary>
[JsonSourceGenerationOptions(
    PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase,
    RespectNullableAnnotations = true,
    RespectRequiredConstructorParameters = true,
    Converters = [typeof(UtcTimestampConverter)])]
[JsonSerializable(typeof(CloudEvent))]
[JsonSerializable(typeof(OrderPlaced))]
[JsonSerializable(typeof(ShipmentRequested))]
public sealed partial class EventJsonContext : JsonSerializerContext;

/// <summary>Writes an instant as UTC with a <c>Z</c> suffix. The built-in converter writes <c>+00:00</c>.</summary>
internal sealed class UtcTimestampConverter : JsonConverter<DateTimeOffset>
{
    public override DateTimeOffset Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options)
        => reader.GetDateTimeOffset().ToUniversalTime();

    public override void Write(Utf8JsonWriter writer, DateTimeOffset value, JsonSerializerOptions options)
    {
        ArgumentNullException.ThrowIfNull(writer);
        writer.WriteStringValue(value.UtcDateTime);
    }
}
