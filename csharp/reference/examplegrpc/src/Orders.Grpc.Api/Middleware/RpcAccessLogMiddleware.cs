using System.Globalization;

using Grpc.Core;

using Microsoft.AspNetCore.Http.Features;

namespace Orders.Grpc.Api.Middleware;

/// <summary>
/// One access record per RPC (csharp/services/grpc-services.md). It runs outside
/// authentication, so a rejected call has a record too. An interceptor cannot do
/// that, because ASP.NET Core rejects the call before the gRPC layer starts.
/// </summary>
internal sealed partial class RpcAccessLogMiddleware(
    RequestDelegate next, ILogger<RpcAccessLogMiddleware> logger, TimeProvider time)
{
    private const string StatusTrailer = "grpc-status";
    private const string RequestIdHeader = "x-request-id";
    private const int MaxRequestIdLength = 64;

    public async Task InvokeAsync(HttpContext context)
    {
        ArgumentNullException.ThrowIfNull(context);
        if (!IsGrpc(context.Request))
        {
            await next(context).ConfigureAwait(false);
            return;
        }

        string inbound = context.Request.Headers[RequestIdHeader].ToString();
        if (IsWellFormed(inbound))
        {
            context.TraceIdentifier = inbound;
        }

        long start = time.GetTimestamp();
        try
        {
            await next(context).ConfigureAwait(false);
        }
        finally
        {
            string method = context.Request.Path;
            var status = Status(context);
            double durationMs = time.GetElapsedTime(start).TotalMilliseconds;
            LogRpc(method, status, durationMs, context.TraceIdentifier);
        }
    }

    internal static bool IsWellFormed(string candidate)
        => candidate.Length is > 0 and <= MaxRequestIdLength
            && candidate.All(static c => char.IsAsciiLetterOrDigit(c) || c is '-' or '_' or '.');

    private static bool IsGrpc(HttpRequest request)
        => request.ContentType?.StartsWith("application/grpc", StringComparison.OrdinalIgnoreCase) == true;

    /// <summary>The gRPC status is in the trailers, or in the headers when the response has no body.</summary>
    private static StatusCode Status(HttpContext context)
    {
        var trailers = context.Features.Get<IHttpResponseTrailersFeature>()?.Trailers;
        string status = trailers?[StatusTrailer].ToString() is { Length: > 0 } trailer
            ? trailer
            : context.Response.Headers[StatusTrailer].ToString();
        if (int.TryParse(status, NumberStyles.None, CultureInfo.InvariantCulture, out int code))
        {
            return (StatusCode)code;
        }

        // Rejected before the gRPC layer. Clients map the HTTP status the same way.
        return context.Response.StatusCode switch
        {
            StatusCodes.Status401Unauthorized => StatusCode.Unauthenticated,
            StatusCodes.Status403Forbidden => StatusCode.PermissionDenied,
            _ => StatusCode.Unknown,
        };
    }

    [LoggerMessage(Level = LogLevel.Information,
        Message = "rpc {Method} {StatusCode} {DurationMs:F1}ms request_id={RequestId}")]
    private partial void LogRpc(string method, StatusCode statusCode, double durationMs, string requestId);
}
