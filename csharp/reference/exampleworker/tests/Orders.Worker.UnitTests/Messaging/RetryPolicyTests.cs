using Orders.Worker.Core.Messaging;

using Xunit;

namespace Orders.Worker.UnitTests.Messaging;

/// <summary>The retry schedule of platform/events.md.</summary>
public sealed class RetryPolicyTests
{
    [Fact]
    public void Ceilings_FollowThePlatform_AndTheFifthAttemptIsTheLast()
    {
        var policy = new RetryPolicy(() => 1.0);

        double[] seconds = [.. Enumerable.Range(1, 4).Select(attempt =>
        {
            Assert.True(policy.TryGetDelay(attempt, out var delay));
            return delay.TotalSeconds;
        })];

        Assert.Equal([1, 4, 16, 60], seconds);
        Assert.False(policy.TryGetDelay(5, out _));
        Assert.False(policy.TryGetDelay(6, out _));
        Assert.Equal(5, RetryPolicy.MaxAttempts);
    }

    [Fact]
    public void OutageWaits_GrowToSixtySeconds_AndNeverEnd()
    {
        var policy = new RetryPolicy(() => 1.0);

        double[] seconds = [.. Enumerable.Range(0, 6).Select(checks => policy.GetOutageDelay(checks).TotalSeconds)];

        Assert.Equal([1, 4, 16, 60, 60, 60], seconds);
        Assert.Equal(TimeSpan.FromSeconds(60), policy.GetOutageDelay(int.MaxValue));
    }

    [Fact]
    public void Jitter_StartsAtZero()
    {
        Assert.True(new RetryPolicy(() => 0.0).TryGetDelay(4, out var delay));
        Assert.Equal(TimeSpan.Zero, delay);
    }
}
