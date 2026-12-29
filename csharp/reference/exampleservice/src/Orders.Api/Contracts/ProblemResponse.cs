using System.Text.Json.Serialization;

using Orders.Api.Errors;

namespace Orders.Api.Contracts;

/// <summary>An error, as RFC 9457 defines it. Branch on <c>code</c>.</summary>
internal sealed record ProblemResponse
{
    public required string Type { get; init; }

    public required string Title { get; init; }

    public required int Status { get; init; }

    public required string Detail { get; init; }

    public required string Code { get; init; }

    /// <summary>Send this value when you report the error.</summary>
    public required string RequestId { get; init; }

    /// <summary>Present on a validation failure only.</summary>
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public IReadOnlyList<FieldError>? Errors { get; init; }
}
