using Microsoft.AspNetCore.Authorization;
using Microsoft.AspNetCore.Authorization.Policy;

using Orders.Api.Telemetry;

namespace Orders.Api.Auth;

/// <summary>Writes an audit record for each denial, then lets the framework answer.</summary>
internal sealed class AuditingAuthorizationResultHandler(AuditLogger audit) : IAuthorizationMiddlewareResultHandler
{
    private readonly AuthorizationMiddlewareResultHandler _inner = new();

    public Task HandleAsync(
        RequestDelegate next,
        HttpContext context,
        AuthorizationPolicy policy,
        PolicyAuthorizationResult authorizeResult)
    {
        ArgumentNullException.ThrowIfNull(context);
        ArgumentNullException.ThrowIfNull(authorizeResult);
        if (authorizeResult.Forbidden)
        {
            audit.AuthorizationDenied(context);
        }

        return _inner.HandleAsync(next, context, policy, authorizeResult);
    }
}
