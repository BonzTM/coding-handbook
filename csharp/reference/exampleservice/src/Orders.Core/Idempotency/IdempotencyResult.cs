namespace Orders.Core.Idempotency;

/// <summary>
/// Outcome of an idempotent write. The hierarchy is closed, so a switch that
/// handles each case needs no default arm.
/// </summary>
public closed record IdempotencyResult
{
    /// <summary>The operation ran and its response is stored.</summary>
    public sealed record Executed(StoredResponse Response) : IdempotencyResult;

    /// <summary>The same request completed before. Send the stored response again.</summary>
    public sealed record Replayed(StoredResponse Response) : IdempotencyResult;

    /// <summary>Another request with this key holds the lock (409).</summary>
    public sealed record InProgress : IdempotencyResult;

    /// <summary>The key was used for a different request (422).</summary>
    public sealed record KeyReused : IdempotencyResult;
}
