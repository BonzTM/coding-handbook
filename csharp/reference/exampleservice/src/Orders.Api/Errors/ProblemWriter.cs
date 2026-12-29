using Microsoft.AspNetCore.Mvc;

using Orders.Api.Contracts;

namespace Orders.Api.Errors;

/// <summary>
/// Writes every error body of the service. The framework hands it each failure:
/// endpoint results, validation, status codes without a body and exceptions. It
/// replaces the framework's text, because that text can name internal types.
/// </summary>
internal sealed class ProblemWriter : IProblemDetailsWriter
{
    private const string ContentType = "application/problem+json";

    public bool CanWrite(ProblemDetailsContext context) => true;

    public ValueTask WriteAsync(ProblemDetailsContext context)
    {
        ArgumentNullException.ThrowIfNull(context);
        var details = context.ProblemDetails;
        var kind = ProblemKinds.ForType(details.Type)
            ?? ProblemKinds.ForStatus(details.Status ?? context.HttpContext.Response.StatusCode);
        return new ValueTask(WriteAsync(context.HttpContext, kind, FieldErrorsOf(details)));
    }

    public static Task WriteAsync(HttpContext http, ProblemKind kind, IReadOnlyList<FieldError>? errors = null)
    {
        ArgumentNullException.ThrowIfNull(http);
        ArgumentNullException.ThrowIfNull(kind);
        http.Response.StatusCode = kind.Status;
        var body = new ProblemResponse
        {
            Type = kind.Type,
            Title = kind.Title,
            Status = kind.Status,
            Detail = kind.Detail,
            Code = kind.Code,
            RequestId = http.TraceIdentifier,
            Errors = errors,
        };
        return http.Response.WriteAsJsonAsync(
            body, OrdersJsonContext.Default.ProblemResponse, ContentType, http.RequestAborted);
    }

    private static List<FieldError>? FieldErrorsOf(ProblemDetails details)
        => details is HttpValidationProblemDetails validation
            ? [.. validation.Errors.SelectMany(entry => entry.Value.Select(
                message => FieldErrors.Parse(FieldErrors.FromPropertyPath(entry.Key), message)))]
            : null;
}
