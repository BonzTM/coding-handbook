using System.Buffers;
using System.Diagnostics.CodeAnalysis;
using System.Globalization;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization.Metadata;
using System.Text.RegularExpressions;

using Orders.Core.Idempotency;

namespace Orders.Api.Idempotency;

/// <summary>
/// The Idempotency-Key header and the request fingerprint
/// (platform/http-contract.md, Idempotent Writes).
/// </summary>
internal static partial class IdempotencyKey
{
    public const string HeaderName = "Idempotency-Key";

    public static bool IsWellFormed([NotNullWhen(true)] string? key) => key is not null && WellFormed().IsMatch(key);

    /// <summary>
    /// The SHA-256 of the values in the path and the query, and of the bound body.
    /// With the body alone, the same key on /orders/2/copies would return the stored
    /// answer of /orders/1/copies. The body limit already applied, and white space
    /// in the JSON does not change the hash.
    /// </summary>
    public static string Fingerprint<T>(HttpRequest request, T body, JsonTypeInfo<T> type)
    {
        ArgumentNullException.ThrowIfNull(request);
        var buffer = new ArrayBufferWriter<byte>();
        using (var json = new Utf8JsonWriter(buffer))
        {
            json.WriteStartArray();
            foreach (var (name, value) in request.RouteValues.OrderBy(pair => pair.Key, StringComparer.Ordinal))
            {
                json.WriteStringValue(name);
                json.WriteStringValue(Convert.ToString(value, CultureInfo.InvariantCulture));
            }

            json.WriteStringValue(request.QueryString.Value);
            JsonSerializer.Serialize(json, body, type);
            json.WriteEndArray();
        }

        return Convert.ToHexStringLower(SHA256.HashData(buffer.WrittenSpan));
    }

    [GeneratedRegex(@"^[A-Za-z0-9._:-]{1,128}\z", RegexOptions.CultureInvariant)]
    private static partial Regex WellFormed();
}

/// <summary>
/// Sends a stored response byte for byte. The first execution uses it too, so a
/// replay cannot differ from the original.
/// </summary>
internal sealed class StoredResponseResult(StoredResponse stored, bool replayed) : IResult
{
    public const string ReplayHeaderName = "Idempotency-Replayed";

    public Task ExecuteAsync(HttpContext httpContext)
    {
        ArgumentNullException.ThrowIfNull(httpContext);
        var response = httpContext.Response;
        response.StatusCode = stored.StatusCode;
        response.ContentType = stored.ContentType;
        response.ContentLength = stored.Body.Length;
        if (stored.Location is not null)
        {
            response.Headers.Location = stored.Location;
        }

        if (replayed)
        {
            response.Headers[ReplayHeaderName] = "true";
        }

        return response.Body.WriteAsync(stored.Body, httpContext.RequestAborted).AsTask();
    }
}
