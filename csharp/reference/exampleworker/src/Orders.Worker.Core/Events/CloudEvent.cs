using System.Text.Json;
using System.Text.Json.Serialization;

namespace Orders.Worker.Core.Events;

/// <summary>
/// The envelope of every message (platform/events.md, Envelope). The member
/// names are the CloudEvents attribute names. Unknown members are ignored, so an
/// added attribute or property is a compatible change.
/// </summary>
public sealed record CloudEvent
{
    public const string SpecVersion = "1.0";
    public const string ContentType = "application/cloudevents+json";
    public const int MaxAttributeLength = 256;

    [JsonPropertyName("specversion")]
    public string Version { get; init; } = SpecVersion;

    [JsonPropertyName("id")]
    public required string Id { get; init; }

    [JsonPropertyName("source")]
    public required string Source { get; init; }

    [JsonPropertyName("type")]
    public required string Type { get; init; }

    /// <summary>The entity ID. It is also the ordering key.</summary>
    [JsonPropertyName("subject")]
    public required string Subject { get; init; }

    [JsonPropertyName("time")]
    public required DateTimeOffset Time { get; init; }

    [JsonPropertyName("datacontenttype")]
    public string DataContentType { get; init; } = "application/json";

    [JsonPropertyName("traceparent")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? TraceParent { get; init; }

    [JsonPropertyName("tenantid")]
    public required string TenantId { get; init; }

    [JsonPropertyName("data")]
    public required JsonElement Data { get; init; }

    /// <exception cref="InvalidEventException">The bytes are not a complete envelope.</exception>
    public static CloudEvent Parse(ReadOnlySpan<byte> body)
    {
        CloudEvent? envelope;
        try
        {
            envelope = JsonSerializer.Deserialize(body, EventJsonContext.Default.CloudEvent);
        }
        catch (JsonException exception)
        {
            throw new InvalidEventException("The body is not a CloudEvents envelope.", exception);
        }

        if (envelope is null || envelope.Version != SpecVersion || !envelope.HasValidAttributes())
        {
            throw new InvalidEventException("The envelope has a missing or invalid attribute.");
        }

        return envelope;
    }

    public byte[] ToJson() => JsonSerializer.SerializeToUtf8Bytes(this, EventJsonContext.Default.CloudEvent);

    private bool HasValidAttributes()
        => new[] { Id, Source, Type, Subject, TenantId }.All(IsValidAttribute);

    /// <summary>
    /// PostgreSQL refuses a NUL character. Without this check, the write of the
    /// attempt would fail on every delivery, which looks like an outage.
    /// </summary>
    private static bool IsValidAttribute(string value)
        => !string.IsNullOrWhiteSpace(value) && value.Length <= MaxAttributeLength && !value.Any(char.IsControl);
}
