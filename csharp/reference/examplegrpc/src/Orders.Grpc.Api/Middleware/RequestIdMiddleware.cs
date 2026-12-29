using System.Text.RegularExpressions;

using Orders.Grpc.Api.Telemetry;

namespace Orders.Grpc.Api.Middleware;

/// <summary>
/// Outermost. It accepts a well-formed X-Request-Id or creates one, returns it on
/// every response and adds it to every log record of the request
/// (platform/http-contract.md, Headers And Limits).
/// </summary>
internal sealed partial class RequestIdMiddleware(RequestDelegate next, ILogger<RequestIdMiddleware> logger)
{
    public const string HeaderName = "X-Request-Id";

    public async Task InvokeAsync(HttpContext context)
    {
        ArgumentNullException.ThrowIfNull(context);
        string inbound = context.Request.Headers[HeaderName].ToString();
        context.TraceIdentifier = IsWellFormed(inbound) ? inbound : Guid.CreateVersion7().ToString();

        // OnStarting, because the exception handler clears earlier headers.
        context.Response.OnStarting(static state =>
        {
            var http = (HttpContext)state;
            http.Response.Headers[HeaderName] = http.TraceIdentifier;
            return Task.CompletedTask;
        }, context);

        var scope = new KeyValuePair<string, object?>[]
        {
            new(PlatformLogFormatter.RequestIdKey, context.TraceIdentifier),
        };
        using (logger.BeginScope(scope))
        {
            await next(context).ConfigureAwait(false);
        }
    }

    internal static bool IsWellFormed(string candidate) => WellFormed().IsMatch(candidate);

    [GeneratedRegex(@"^[A-Za-z0-9._-]{1,64}\z", RegexOptions.CultureInvariant)]
    private static partial Regex WellFormed();
}
