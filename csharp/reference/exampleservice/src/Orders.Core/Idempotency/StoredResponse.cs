namespace Orders.Core.Idempotency;

/// <summary>
/// The response of an idempotent write. A replay sends exactly these bytes.
/// </summary>
public sealed record StoredResponse(
    int StatusCode,
    string ContentType,
    ReadOnlyMemory<byte> Body,
    string? Location);
