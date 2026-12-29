using System.Text.Json;
using System.Text.Json.Serialization;

namespace Orders.Api.Json;

/// <summary>
/// Writes an instant as UTC with a <c>Z</c> suffix. The built-in converter
/// writes <c>+00:00</c> (platform/http-contract.md, JSON).
/// </summary>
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
