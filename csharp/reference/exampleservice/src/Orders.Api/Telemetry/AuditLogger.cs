using Orders.Api.Auth;
using Orders.Api.Errors;
using Orders.Core.Identity;

namespace Orders.Api.Telemetry;

/// <summary>
/// The audit stream (platform/security.md, Audit). The records use their own
/// logger category, whose level is fixed in code, and carry
/// <c>"stream": "audit"</c> so that the platform can route them. They name
/// resources by ID and never hold a payload, a token or a secret.
/// </summary>
internal sealed partial class AuditLogger(ILoggerFactory loggerFactory)
{
    public const string CategoryName = "Orders.Audit";

    private const string Stream = "audit";
    private const string Unknown = "unknown";

    private readonly ILogger _logger = loggerFactory.CreateLogger(CategoryName);

    public void AuthenticationFailed(HttpContext http)
    {
        ArgumentNullException.ThrowIfNull(http);
        Record(http, Unknown, Unknown, "authenticate", http.Request.Path, "failure");
    }

    public void AuthorizationDenied(HttpContext http)
    {
        ArgumentNullException.ThrowIfNull(http);
        http.User.TryGetCaller(out var caller);
        Record(
            http,
            caller?.Subject ?? Unknown,
            caller?.Tenant.Value ?? Unknown,
            http.Request.Method,
            http.Request.Path,
            "denied");
    }

    public void Changed(HttpContext http, CallerPrincipal caller, string action, string resource)
        => Changed(http, caller, action, resource, "success");

    /// <summary>
    /// Runs a write. When it is cut off, for example by the deadline or by a lost
    /// connection, it can be committed or not. The record then says "unknown". A
    /// domain failure changed nothing and needs no record.
    /// </summary>
    public async Task<T> TrackAsync<T>(
        HttpContext http, CallerPrincipal caller, string action, string resource, Func<Task<T>> write)
    {
        ArgumentNullException.ThrowIfNull(write);
        try
        {
            return await write().ConfigureAwait(false);
        }
        catch (Exception exception) when (IsCutOff(exception))
        {
            Changed(http, caller, action, resource, Unknown);
            throw;
        }
    }

    private static bool IsCutOff(Exception exception)
        => exception is OperationCanceledException || ProblemExceptionHandler.IsDatabaseUnavailable(exception);

    private void Changed(HttpContext http, CallerPrincipal caller, string action, string resource, string result)
    {
        ArgumentNullException.ThrowIfNull(caller);
        Record(http, caller.Subject, caller.Tenant.Value, action, resource, result);
    }

    private void Record(HttpContext http, string actor, string tenant, string action, string resource, string result)
    {
        ArgumentNullException.ThrowIfNull(http);
        string source = http.Connection.RemoteIpAddress?.ToString() ?? Unknown;
        Write(_logger, Stream, source, actor, tenant, action, resource, result);
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "audit event")]
    private static partial void Write(
        ILogger logger,
        string stream,
        string source,
        string actor,
        string tenant,
        string action,
        string resource,
        string result);
}
