using System.Diagnostics.CodeAnalysis;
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
    /// The SHA-256 of the bound body. The body limit already applied when the
    /// framework read it, and white space in the JSON does not change the hash.
    /// </summary>
    public static string Fingerprint<T>(T body, JsonTypeInfo<T> type)
        => Convert.ToHexStringLower(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(body, type)));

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
