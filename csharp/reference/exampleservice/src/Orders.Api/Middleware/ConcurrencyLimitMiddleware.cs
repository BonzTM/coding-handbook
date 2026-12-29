using System.Globalization;

using Microsoft.AspNetCore.Http.Metadata;
using Microsoft.Extensions.Options;

using Orders.Api.Errors;

namespace Orders.Api.Middleware;

/// <summary>
/// Refuses new requests at once while too many are in progress
/// (platform/http-contract.md, Errors). A queue would make every request slow.
/// It runs before authentication, because checking tokens is part of the load.
/// The probes always pass, or an overload would restart the instance.
/// </summary>
internal sealed class ConcurrencyLimitMiddleware(RequestDelegate next, IOptions<HttpServerOptions> options)
{
    private const int RetryAfterSeconds = 1;

    private int _inProgress;

    public async Task InvokeAsync(HttpContext context)
    {
        ArgumentNullException.ThrowIfNull(context);
        if (context.GetEndpoint()?.Metadata.GetMetadata<IDisableHttpMetricsMetadata>() is not null)
        {
            await next(context).ConfigureAwait(false);
            return;
        }

        try
        {
            if (Interlocked.Increment(ref _inProgress) > options.Value.MaxConcurrentRequests)
            {
                context.Response.Headers.RetryAfter = RetryAfterSeconds.ToString(CultureInfo.InvariantCulture);
                await ProblemWriter.WriteAsync(context, ProblemKinds.Overloaded).ConfigureAwait(false);
                return;
            }

            await next(context).ConfigureAwait(false);
        }
        finally
        {
            Interlocked.Decrement(ref _inProgress);
        }
    }
}
