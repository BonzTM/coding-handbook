namespace Orders.Core.Idempotency;

/// <summary>
/// Runs a write at most once for each <see cref="IdempotencyScope"/>. The
/// claim, the write and the stored response share one database transaction
/// (platform/http-contract.md, Idempotent Writes). When <c>operation</c> throws,
/// nothing is stored and the client can retry with the same key.
/// </summary>
public interface IIdempotencyRunner
{
    /// <param name="scope">Who does what, with which key.</param>
    /// <param name="fingerprint">Hash of the request. A different hash for the same scope is a reused key.</param>
    /// <param name="operation">
    /// The write. It can run more than once, because a transient database error
    /// restarts the transaction. Give it no other side effect.
    /// </param>
    /// <param name="cancellationToken">Cancels the transaction, which stores nothing.</param>
    Task<IdempotencyResult> RunAsync(
        IdempotencyScope scope,
        string fingerprint,
        Func<CancellationToken, Task<StoredResponse>> operation,
        CancellationToken cancellationToken);
}
