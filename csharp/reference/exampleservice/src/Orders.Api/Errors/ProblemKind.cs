using Microsoft.AspNetCore.Mvc;

namespace Orders.Api.Errors;

/// <summary>
/// One kind of failure with its fixed status, code, title and safe text
/// (platform/http-contract.md, Errors). Clients branch on <see cref="Code"/>.
/// Add a kind; never change the meaning of one.
/// </summary>
internal sealed record ProblemKind(int Status, string Code, string Title, string Detail)
{
    public string Type => "/problems/" + Code.Replace('_', '-');

    /// <summary>For an endpoint result. <see cref="ProblemWriter"/> finds the kind again by its type.</summary>
    public ProblemDetails ToProblemDetails() => new() { Type = Type, Status = Status };
}

/// <summary>The shared codes, then the domain codes of this service.</summary>
internal static class ProblemKinds
{
    public static readonly ProblemKind MalformedRequest = new(400, "malformed_request", "Malformed request", "The request body is not valid JSON.");
    public static readonly ProblemKind ValidationFailed = new(400, "validation_failed", "Validation failed", "One or more fields are invalid.");
    public static readonly ProblemKind IdempotencyKeyInvalid = new(400, "idempotency_key_invalid", "Idempotency key missing or invalid", "Send an Idempotency-Key header with 1 to 128 letters, digits, '.', '_', ':' or '-'.");
    public static readonly ProblemKind Unauthenticated = new(401, "unauthenticated", "Unauthenticated", "Send a valid access token.");
    public static readonly ProblemKind Forbidden = new(403, "forbidden", "Forbidden", "The access token does not permit this operation.");
    public static readonly ProblemKind NotFound = new(404, "not_found", "Not found", "The resource does not exist.");
    public static readonly ProblemKind MethodNotAllowed = new(405, "method_not_allowed", "Method not allowed", "The resource does not support this method.");
    public static readonly ProblemKind Conflict = new(409, "conflict", "Conflict", "The request conflicts with the current state.");
    public static readonly ProblemKind VersionConflict = new(409, "version_conflict", "Version conflict", "The resource changed after you read it.");
    public static readonly ProblemKind IdempotencyInProgress = new(409, "idempotency_in_progress", "Request in progress", "A request with this idempotency key is still in progress. Retry later.");
    public static readonly ProblemKind PayloadTooLarge = new(413, "payload_too_large", "Payload too large", "The request body is over the size limit.");
    public static readonly ProblemKind UnsupportedMediaType = new(415, "unsupported_media_type", "Unsupported media type", "Send the request body as application/json.");
    public static readonly ProblemKind IdempotencyKeyReused = new(422, "idempotency_key_reused", "Idempotency key reused", "This idempotency key belongs to a different request. Use a new key.");
    public static readonly ProblemKind RateLimited = new(429, "rate_limited", "Too many requests", "Wait for the time in the Retry-After header.");
    public static readonly ProblemKind InternalError = new(500, "internal_error", "Internal error", "The service could not complete the request.");
    public static readonly ProblemKind DependencyUnavailable = new(503, "dependency_unavailable", "Dependency unavailable", "A required dependency does not answer. Retry later.");
    public static readonly ProblemKind Overloaded = new(503, "overloaded", "Overloaded", "The service has too many requests in progress. Wait for the time in the Retry-After header.");
    public static readonly ProblemKind DeadlineExceeded = new(504, "deadline_exceeded", "Deadline exceeded", "The request took too long.");

    public static readonly ProblemKind DuplicateOrder = new(409, "duplicate_order", "Duplicate order", "An order with this externalReference already exists.");
    public static readonly ProblemKind OrderClosed = new(422, "order_closed", "Order closed", "A shipped or cancelled order cannot change.");

    private static readonly ProblemKind[] _all =
    [
        MalformedRequest, ValidationFailed, IdempotencyKeyInvalid, Unauthenticated, Forbidden, NotFound,
        MethodNotAllowed, Conflict, VersionConflict, IdempotencyInProgress, PayloadTooLarge,
        UnsupportedMediaType, IdempotencyKeyReused, RateLimited, InternalError, DependencyUnavailable,
        Overloaded, DeadlineExceeded, DuplicateOrder, OrderClosed,
    ];

    public static ProblemKind? ForType(string? type)
        => Array.Find(_all, kind => string.Equals(kind.Type, type, StringComparison.Ordinal));

    /// <summary>The kind for a status that the framework set, for example 404 for an unmatched route.</summary>
    public static ProblemKind ForStatus(int status) => status switch
    {
        400 => ValidationFailed,
        409 => Conflict,
        _ => Array.Find(_all, kind => kind.Status == status)
            ?? (status < 500 ? ValidationFailed with { Status = status } : InternalError with { Status = status }),
    };
}
