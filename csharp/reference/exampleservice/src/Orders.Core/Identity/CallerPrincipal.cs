namespace Orders.Core.Identity;

/// <summary>
/// The authenticated caller. The host builds it from the validated token and
/// passes it into every use case, so Core never reads ambient state. The tenant
/// comes only from here (platform/security.md, Claims And Roles).
/// </summary>
public sealed record CallerPrincipal
{
    public CallerPrincipal(string subject, TenantId tenant, IEnumerable<string> roles)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(subject);
        ArgumentNullException.ThrowIfNull(roles);
        Subject = subject;
        Tenant = tenant;
        Roles = roles.ToHashSet(StringComparer.Ordinal);
    }

    public string Subject { get; }

    public TenantId Tenant { get; }

    public IReadOnlySet<string> Roles { get; }

    public bool HasRole(string role) => Roles.Contains(role);
}
