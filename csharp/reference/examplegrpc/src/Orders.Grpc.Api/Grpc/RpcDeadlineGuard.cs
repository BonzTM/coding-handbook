using Grpc.Core;

namespace Orders.Grpc.Api.Grpc;

/// <summary>
/// The server-side limit for one RPC (platform/operations.md, Deadlines). The
/// framework enforces the deadline of the client, but the client can send none or
/// a very long one. Pass <see cref="Token"/> to every call that waits.
/// </summary>
internal sealed class RpcDeadlineGuard : IDisposable
{
    private readonly CancellationTokenSource _ceiling;
    private readonly CancellationTokenSource _linked;

    private RpcDeadlineGuard(CancellationTokenSource ceiling, CancellationToken callToken)
    {
        _ceiling = ceiling;
        _linked = CancellationTokenSource.CreateLinkedTokenSource(callToken, ceiling.Token);
    }

    /// <summary>Ends with the client, with its deadline or with the server limit, whichever is first.</summary>
    public CancellationToken Token => _linked.Token;

    public static RpcDeadlineGuard Bind(ServerCallContext context, TimeSpan maxRpcDuration, TimeProvider time)
    {
        ArgumentNullException.ThrowIfNull(context);
        return Bind(maxRpcDuration, time, context.CancellationToken);
    }

    internal static RpcDeadlineGuard Bind(TimeSpan maxRpcDuration, TimeProvider time, CancellationToken callToken)
        => new(new CancellationTokenSource(maxRpcDuration, time), callToken);

    public void Dispose()
    {
        _linked.Dispose();
        _ceiling.Dispose();
    }
}
