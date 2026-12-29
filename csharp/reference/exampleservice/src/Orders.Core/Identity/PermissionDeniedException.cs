namespace Orders.Core.Identity;

/// <summary>
/// The caller lacks the role that a use case requires. The transport maps it
/// to 403.
/// </summary>
public sealed class PermissionDeniedException(string subject, string requiredRole)
    : Exception("The caller does not have the required role.")
{
    public string Subject { get; } = subject;

    public string RequiredRole { get; } = requiredRole;
}
