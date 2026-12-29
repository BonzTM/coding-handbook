using System.Security.Claims;

using Orders.Core.Idempotency;
using Orders.Core.Identity;

namespace Orders.Api.Auth;

/// <summary>
/// Token claim names (platform/security.md, Claims And Roles) and the one
/// conversion from claims to the domain's <see cref="CallerPrincipal"/>.
/// </summary>
internal static class CallerClaims
{
    public const string Subject = "sub";
    public const string Tenant = "tenant_id";
    public const string Roles = "roles";

    /// <summary>False when `sub` or `tenant_id` is missing, empty or too long.</summary>
    public static bool TryGetCaller(this ClaimsPrincipal principal, out CallerPrincipal? caller)
    {
        ArgumentNullException.ThrowIfNull(principal);
        string? subject = principal.FindFirstValue(Subject);
        string? tenant = principal.FindFirstValue(Tenant);
        if (string.IsNullOrWhiteSpace(subject)
            || string.IsNullOrWhiteSpace(tenant)
            || subject.Length > IdempotencyScope.MaxSubjectLength
            || tenant.Length > TenantId.MaxLength)
        {
            caller = null;
            return false;
        }

        var roles = principal.FindAll(Roles).Select(claim => claim.Value);
        caller = new CallerPrincipal(subject, new TenantId(tenant), roles);
        return true;
    }

    /// <summary>
    /// The caller of an authenticated request. Authentication already rejected
    /// a token without these claims, so a failure here is a wiring bug.
    /// </summary>
    public static CallerPrincipal RequiredCaller(this ClaimsPrincipal principal)
        => principal.TryGetCaller(out var caller)
            ? caller!
            : throw new InvalidOperationException("The request reached a handler without an authenticated caller.");
}
