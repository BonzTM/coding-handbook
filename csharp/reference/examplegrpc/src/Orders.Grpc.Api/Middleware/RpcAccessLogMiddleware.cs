using System.Globalization;
using System.Text.Json;

using Grpc.Core;

using Microsoft.AspNetCore.Http.Features;
using Microsoft.AspNetCore.Http.Metadata;

using Orders.Grpc.Api.Telemetry;

namespace Orders.Grpc.Api.Middleware;

/// <summary>
/// One access record and one measurement per RPC (platform/operations.md, Logs and Metrics). It runs outside
/// authentication, so a rejected call has a record too. An interceptor cannot do
/// that, because ASP.NET Core rejects the call before the gRPC layer starts.
/// </summary>
internal sealed partial class RpcAccessLogMiddleware(
    RequestDelegate next, OrdersGrpcMetrics metrics, ILogger<RpcAccessLogMiddleware> logger, TimeProvider time)
{
    private const string StatusTrailer = "grpc-status";
    private const string ClientClosed = "client_closed_request";

    public async Task InvokeAsync(HttpContext context)
    {
        ArgumentNullException.ThrowIfNull(context);
        long start = time.GetTimestamp();
        try
        {
            await next(context).ConfigureAwait(false);
        }
        finally
        {
            Write(context, time.GetElapsedTime(start));
        }
    }

    private void Write(HttpContext context, TimeSpan duration)
    {
        var endpoint = context.GetEndpoint();
        if (endpoint?.Metadata.GetMetadata<IDisableHttpMetricsMetadata>() is not null)
        {
            return; // a probe
        }

        double durationMs = duration.TotalMilliseconds;
        string? path = (endpoint as RouteEndpoint)?.RoutePattern.RawText;
        string route = path ?? "unmatched";
        bool isGone = context.RequestAborted.IsCancellationRequested;
        var result = isGone ? StatusCode.Cancelled : Status(context);
        string grpcStatus = result.ToString();
        metrics.CallCompleted(
            path?.TrimStart('/') ?? "_OTHER",
            JsonNamingPolicy.SnakeCaseUpper.ConvertName(grpcStatus),
            duration);
        if (isGone)
        {
            // No response reached the client, whatever status the handler set.
            int closed = StatusCodes.Status499ClientClosedRequest;
            LogDisconnect(context.Request.Method, route, closed, grpcStatus, ClientClosed, durationMs);
            return;
        }

        LogRequest(context.Request.Method, route, context.Response.StatusCode, grpcStatus, durationMs);
    }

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
            StatusCodes.Status404NotFound => StatusCode.Unimplemented,
            StatusCodes.Status503ServiceUnavailable => StatusCode.Unavailable,
            _ => StatusCode.Unknown,
        };
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "request completed")]
    private partial void LogRequest(
        string httpMethod, string httpRoute, int httpStatus, string grpcStatus, double durationMs);

    [LoggerMessage(Level = LogLevel.Information, Message = "request completed")]
    private partial void LogDisconnect(
        string httpMethod, string httpRoute, int httpStatus, string grpcStatus, string code, double durationMs);
}
