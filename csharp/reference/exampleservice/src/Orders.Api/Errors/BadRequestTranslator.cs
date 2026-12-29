using System.Text.Json;
using System.Text.RegularExpressions;

using Microsoft.AspNetCore.Http.Metadata;

using Orders.Api.Contracts;

namespace Orders.Api.Errors;

/// <summary>
/// Turns a binding failure into a problem. The framework's own message names CLR
/// types, for example "JSON deserialization for type 'Orders.Api...'", so none of
/// its text reaches the client.
/// </summary>
internal static partial class BadRequestTranslator
{
    public static (ProblemKind Kind, IReadOnlyList<FieldError>? Errors) Translate(
        BadHttpRequestException exception, Endpoint? endpoint)
    {
        ArgumentNullException.ThrowIfNull(exception);
        if (exception.StatusCode != StatusCodes.Status400BadRequest)
        {
            return (ProblemKinds.ForStatus(exception.StatusCode), null);
        }

        if (exception.InnerException is JsonException json)
        {
            return TranslateJson(json, endpoint);
        }

        var parameter = ParameterFailure().Match(exception.Message);
        return parameter.Success
            ? (ProblemKinds.ValidationFailed,
                [new FieldError(parameter.Groups["name"].Value, FieldErrors.InvalidType, "The value has the wrong type.")])
            : (ProblemKinds.MalformedRequest, null);
    }

    private static (ProblemKind Kind, IReadOnlyList<FieldError>? Errors) TranslateJson(
        JsonException exception, Endpoint? endpoint)
    {
        // The serializer wraps a syntax error in a second JsonException.
        if (exception.InnerException is JsonException)
        {
            return (ProblemKinds.MalformedRequest, null);
        }

        string field = FieldErrors.ToFieldPath(exception.Path ?? string.Empty);

        var body = endpoint?.Metadata.GetMetadata<IAcceptsMetadata>()?.RequestType;
        var error = FieldErrors.TryParse(field, exception.Message)
            ?? (IsKnownField(body, field)
                ? new FieldError(field, FieldErrors.InvalidType, "The value has the wrong type.")
                : new FieldError(field, FieldErrors.UnknownField, "The field is not part of this request."));
        return (ProblemKinds.ValidationFailed, [error]);
    }

    /// <summary>Follows the path through the wire types. The empty path is the body itself.</summary>
    private static bool IsKnownField(Type? type, string path)
    {
        if (path.Length == 0)
        {
            return true;
        }

        foreach (string segment in path.Split('.'))
        {
            var info = type is null ? null : OrdersJsonContext.Default.GetTypeInfo(type);
            if (int.TryParse(segment, out _) && info?.ElementType is { } element)
            {
                type = element;
                continue;
            }

            type = info?.Properties.FirstOrDefault(property => property.Name == segment)?.PropertyType;
            if (type is null)
            {
                return false;
            }
        }

        return true;
    }

    /// <summary>`Failed to bind parameter "Nullable&lt;int&gt; pageSize" from "abc".`</summary>
    [GeneratedRegex("""^Failed to bind parameter "[^"]* (?<name>\w+)" from """, RegexOptions.CultureInvariant)]
    private static partial Regex ParameterFailure();
}
