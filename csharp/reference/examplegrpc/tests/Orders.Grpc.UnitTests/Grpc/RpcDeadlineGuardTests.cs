using Microsoft.Extensions.Time.Testing;

using Orders.Grpc.Api.Grpc;

using Xunit;

namespace Orders.Grpc.UnitTests.Grpc;

/// <summary>The server limit applies to every RPC, whatever deadline the client sends.</summary>
public sealed class RpcDeadlineGuardTests
{
    private static readonly TimeSpan _limit = TimeSpan.FromSeconds(10);

    [Fact]
    public void Limit_CancelsTheGuard_AndNotTheCall()
    {
        var time = new FakeTimeProvider();
        using var call = new CancellationTokenSource();
        using var guard = RpcDeadlineGuard.Bind(_limit, time, call.Token);
        Assert.False(guard.Token.IsCancellationRequested);

        time.Advance(_limit);

        // The exception interceptor uses this difference: DEADLINE_EXCEEDED or CANCELLED.
        Assert.True(guard.Token.IsCancellationRequested);
        Assert.False(call.Token.IsCancellationRequested);
    }

    [Fact]
    public async Task ClientCancellation_CancelsTheGuard()
    {
        using var call = new CancellationTokenSource();
        using var guard = RpcDeadlineGuard.Bind(_limit, new FakeTimeProvider(), call.Token);

        await call.CancelAsync();

        Assert.True(guard.Token.IsCancellationRequested);
    }
}
