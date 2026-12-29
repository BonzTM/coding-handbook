using System.Text.Json;

namespace Orders.Api.Errors;

/// <summary>
/// The field codes of platform/http-contract.md. A validation attribute gives
/// only a message, so a DTO writes <c>code: message</c> in ErrorMessage and
/// <see cref="Parse"/> splits it. ContractConventionTests checks each DTO.
/// </summary>
internal static class FieldErrors
{
    public const string Required = "required";
    public const string InvalidType = "invalid_type";
    public const string InvalidFormat = "invalid_format";
    public const string OutOfRange = "out_of_range";
    public const string TooShort = "too_short";
    public const string TooLong = "too_long";
    public const string NotAllowed = "not_allowed";
    public const string UnknownField = "unknown_field";

    private const string Separator = ": ";

    private static readonly string[] _codes =
        [Required, InvalidType, InvalidFormat, OutOfRange, TooShort, TooLong, NotAllowed, UnknownField];

    /// <summary>Null when the message has no code. The caller then sends its own text.</summary>
    public static FieldError? TryParse(string field, string message)
    {
        ArgumentNullException.ThrowIfNull(message);
        int end = message.IndexOf(Separator, StringComparison.Ordinal);
        return end > 0 && _codes.Contains(message[..end], StringComparer.Ordinal)
            ? new FieldError(field, message[..end], message[(end + Separator.Length)..])
            : null;
    }

    public static FieldError Parse(string field, string message)
        => TryParse(field, message) ?? new FieldError(field, InvalidFormat, "The value is invalid.");

    /// <summary>`$.items[0].quantity` or `items[0].quantity` becomes `items.0.quantity`.</summary>
    public static string ToFieldPath(string path)
        => path.TrimStart('$')
            .Replace("['", ".", StringComparison.Ordinal)
            .Replace("']", string.Empty, StringComparison.Ordinal)
            .Replace('[', '.')
            .Replace("]", string.Empty, StringComparison.Ordinal)
            .TrimStart('.');

    /// <summary>
    /// `Total.AmountMinor` becomes `total.amountMinor`. Validation reports C#
    /// names; a JSON path already has the names that the client sent.
    /// </summary>
    public static string FromPropertyPath(string path)
        => string.Join('.', ToFieldPath(path).Split('.').Select(JsonNamingPolicy.CamelCase.ConvertName));
}

/// <summary>One invalid field. <c>field</c> is its JSON path.</summary>
internal sealed record FieldError(string Field, string Code, string Message);
