using Orders.Core.Idempotency;

namespace Orders.UnitTests.Fakes;

/// <summary>
/// The contract of <see cref="IIdempotencyRunner"/> without a database, for the
/// transport tests. The integration suite proves the transaction.
/// </summary>
public sealed class InMemoryIdempotencyRunner : IIdempotencyRunner
{
    private readonly Lock _gate = new();
    private readonly HashSet<IdempotencyScope> _running = [];
    private readonly Dictionary<IdempotencyScope, (string Fingerprint, StoredResponse Response)> _stored = [];

    public async Task<IdempotencyResult> RunAsync(
        IdempotencyScope scope,
        string fingerprint,
        Func<CancellationToken, Task<StoredResponse>> operation,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(operation);
        if (Claim(scope, fingerprint) is { } settled)
        {
            return settled;
        }

        try
        {
            var response = await operation(cancellationToken).ConfigureAwait(false);
            lock (_gate)
            {
                _stored[scope] = (fingerprint, response);
            }

            return new IdempotencyResult.Executed(response);
        }
        finally
        {
            lock (_gate)
            {
                _running.Remove(scope);
            }
        }
    }

    private IdempotencyResult? Claim(IdempotencyScope scope, string fingerprint)
    {
        lock (_gate)
        {
            if (_stored.TryGetValue(scope, out var stored))
            {
                return stored.Fingerprint == fingerprint
                    ? new IdempotencyResult.Replayed(stored.Response)
                    : new IdempotencyResult.KeyReused();
            }

            return _running.Add(scope) ? null : new IdempotencyResult.InProgress();
        }
    }
}
