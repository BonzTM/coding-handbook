using System.Text.RegularExpressions;

using Microsoft.AspNetCore.Diagnostics;
using Microsoft.AspNetCore.Http.Metadata;

namespace Orders.Api.Middleware;

/// <summary>
/// One access record per request, including a rejected one. It records the route
/// template and never the raw path, query, body or token
/// (platform/operations.md, Logs).
/// </summary>
internal sealed partial class AccessLogMiddleware(
    RequestDelegate next, ILogger<AccessLogMiddleware> logger, TimeProvider time)
{
    private const string Unmatched = "unmatched";
    private const string ClientClosed = "client_closed_request";

    public async Task InvokeAsync(HttpContext context)
    {
        ArgumentNullException.ThrowIfNull(context);
        long start = time.GetTimestamp();
        await next(context).ConfigureAwait(false);

        // The exception handler replaces the endpoint and keeps the original here.
        var endpoint = context.Features.Get<IExceptionHandlerFeature>()?.Endpoint ?? context.GetEndpoint();
        if (IsProbe(endpoint))
        {
            return;
        }

        string route = Template(endpoint);
        double durationMs = time.GetElapsedTime(start).TotalMilliseconds;
        if (context.RequestAborted.IsCancellationRequested)
        {
            // No response reached the client, whatever status the handler set.
            LogDisconnect(context.Request.Method, route, StatusCodes.Status499ClientClosedRequest, ClientClosed, durationMs);
            return;
        }

        LogRequest(context.Request.Method, route, context.Response.StatusCode, durationMs);
    }

    /// <summary>`/orders/{id:guid}` becomes `/orders/{id}`.</summary>
    internal static string Template(Endpoint? endpoint)
        => endpoint is RouteEndpoint route
            ? Constraint().Replace(route.RoutePattern.RawText ?? Unmatched, "{$1}")
            : Unmatched;

    /// <summary>The probes turn off HTTP metrics. The same mark excludes them here.</summary>
    private static bool IsProbe(Endpoint? endpoint)
        => endpoint?.Metadata.GetMetadata<IDisableHttpMetricsMetadata>() is not null;

    [GeneratedRegex(@"\{\**(\w+)[^}]*\}", RegexOptions.CultureInvariant)]
    private static partial Regex Constraint();

    [LoggerMessage(Level = LogLevel.Information, Message = "request completed")]
    private partial void LogRequest(string httpMethod, string httpRoute, int httpStatus, double durationMs);

    [LoggerMessage(Level = LogLevel.Information, Message = "request completed")]
    private partial void LogDisconnect(
        string httpMethod, string httpRoute, int httpStatus, string code, double durationMs);
}
