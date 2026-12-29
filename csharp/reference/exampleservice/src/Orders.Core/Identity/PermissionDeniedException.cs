namespace Orders.Core.Identity;

/// <summary>
/// The caller lacks the role that a use case requires. The transport maps it
/// to 403.
/// </summary>
public sealed class PermissionDeniedException(string subject, string requiredRole)
    : Exception($"Principal '{subject}' requires role '{requiredRole}'.")
{
    public string Subject { get; } = subject;

    public string RequiredRole { get; } = requiredRole;
}
