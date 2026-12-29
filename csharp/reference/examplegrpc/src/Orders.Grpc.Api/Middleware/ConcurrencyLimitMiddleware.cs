using System.Globalization;

using Grpc.Core;

using Microsoft.AspNetCore.Http.Metadata;
using Microsoft.Extensions.Options;

namespace Orders.Grpc.Api.Middleware;

/// <summary>
/// Refuses new calls at once while too many are in progress (platform/operations.md,
/// gRPC). A queue would make every call slow. It runs before authentication, because
/// checking tokens is part of the load. Health always passes, or an overload would
/// take the instance out of service.
/// </summary>
internal sealed class ConcurrencyLimitMiddleware(RequestDelegate next, IOptions<ServerOptions> options)
{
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
            if (Interlocked.Increment(ref _inProgress) > options.Value.MaxConcurrentCalls)
            {
                Refuse(context.Response);
                return;
            }

            await next(context).ConfigureAwait(false);
        }
        finally
        {
            Interlocked.Decrement(ref _inProgress);
        }
    }

    /// <summary>A response without a body carries the gRPC status in its headers.</summary>
    private static void Refuse(HttpResponse response)
    {
        response.ContentType = "application/grpc";
        response.Headers["grpc-status"] = ((int)StatusCode.ResourceExhausted).ToString(CultureInfo.InvariantCulture);
        response.Headers["grpc-message"] = "too many calls in progress";
    }
}
