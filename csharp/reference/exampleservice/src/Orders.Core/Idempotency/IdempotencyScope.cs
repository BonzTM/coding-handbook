using Orders.Core.Identity;

namespace Orders.Core.Idempotency;

/// <summary>
/// The identity of an idempotent write: tenant, subject, operation and client
/// key. Another user or tenant that sends the same key never receives the
/// stored response (platform/http-contract.md, Idempotent Writes).
/// </summary>
public sealed record IdempotencyScope
{
    public const int MaxKeyLength = 128;
    public const int MaxOperationLength = 128;
    public const int MaxSubjectLength = 256;

    public IdempotencyScope(CallerPrincipal caller, string operation, string key)
    {
        ArgumentNullException.ThrowIfNull(caller);
        ArgumentOutOfRangeException.ThrowIfGreaterThan(caller.Subject.Length, MaxSubjectLength, nameof(caller));
        ArgumentException.ThrowIfNullOrWhiteSpace(operation);
        ArgumentOutOfRangeException.ThrowIfGreaterThan(operation.Length, MaxOperationLength);
        ArgumentException.ThrowIfNullOrWhiteSpace(key);
        ArgumentOutOfRangeException.ThrowIfGreaterThan(key.Length, MaxKeyLength);

        TenantId = caller.Tenant;
        Subject = caller.Subject;
        Operation = operation;
        Key = key;
    }

    public TenantId TenantId { get; }

    public string Subject { get; }

    public string Operation { get; }

    public string Key { get; }
}
