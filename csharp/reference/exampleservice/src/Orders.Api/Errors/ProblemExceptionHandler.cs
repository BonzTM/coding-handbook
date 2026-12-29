using System.Data.Common;

using Microsoft.AspNetCore.Diagnostics;

using Orders.Api.Auth;
using Orders.Api.Telemetry;
using Orders.Core;
using Orders.Core.Identity;
using Orders.Core.Orders;

namespace Orders.Api.Errors;

/// <summary>
/// The one place that maps an exception to a problem
/// (csharp/foundations/errors-and-logging.md). An exception that it does not
/// know returns false. The framework then logs it once at Error and
/// <see cref="ProblemWriter"/> sends an opaque 500.
/// </summary>
internal sealed partial class ProblemExceptionHandler(
    AuditLogger audit, ILogger<ProblemExceptionHandler> logger) : IExceptionHandler
{
    public async ValueTask<bool> TryHandleAsync(
        HttpContext httpContext, Exception exception, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(httpContext);
        if (exception is BadHttpRequestException badRequest)
        {
            var endpoint = httpContext.Features.Get<IExceptionHandlerFeature>()?.Endpoint;
            var (kind, errors) = BadRequestTranslator.Translate(badRequest, endpoint);
            await ProblemWriter.WriteAsync(httpContext, kind, errors).ConfigureAwait(false);
            return true;
        }

        if (Map(exception) is not { } mapped)
        {
            return false;
        }

        if (exception is PermissionDeniedException)
        {
            audit.AuthorizationDenied(httpContext);
        }
        else if (mapped.Status >= StatusCodes.Status500InternalServerError
            && exception is not SigningKeysUnavailableException) // the JwtBearer handler logged it
        {
            // The framework does not log an exception that this class handles.
            LogDependencyFailure(exception);
        }

        await ProblemWriter.WriteAsync(httpContext, mapped).ConfigureAwait(false);
        return true;
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "dependency unavailable")]
    private partial void LogDependencyFailure(Exception exception);

    private static ProblemKind? Map(Exception exception) => exception switch
    {
        OrderNotFoundException => ProblemKinds.NotFound,
        DuplicateOrderException => ProblemKinds.DuplicateOrder,
        OrderVersionConflictException => ProblemKinds.VersionConflict,
        OrderClosedException => ProblemKinds.OrderClosed,
        PermissionDeniedException => ProblemKinds.Forbidden,
        DependencyUnavailableException or SigningKeysUnavailableException => ProblemKinds.DependencyUnavailable,
        _ when IsDatabaseUnavailable(exception) => ProblemKinds.DependencyUnavailable,
        _ => null,
    };

    /// <summary>
    /// The database layer already retried. A transient error that still arrives
    /// here means that PostgreSQL does not answer, or that a deadlock repeats.
    /// </summary>
    internal static bool IsDatabaseUnavailable(Exception? exception)
    {
        for (; exception is not null; exception = exception.InnerException)
        {
            if (exception is DbException { IsTransient: true })
            {
                return true;
            }
        }

        return false;
    }
}
