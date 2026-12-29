namespace Orders.Worker.Core.Messaging;

/// <summary>
/// The shared retry schedule (platform/events.md, Retry And Dead Letters). Each
/// wait is a random time from zero to its ceiling.
/// </summary>
public sealed class RetryPolicy(Func<double> random)
{
    private static readonly TimeSpan[] _ceilings =
    [
        TimeSpan.FromSeconds(1), TimeSpan.FromSeconds(4), TimeSpan.FromSeconds(16), TimeSpan.FromSeconds(60),
    ];

    public static int MaxAttempts => _ceilings.Length + 1;

    /// <summary>For one message. False when <paramref name="attempts"/> used them all.</summary>
    public bool TryGetDelay(int attempts, out TimeSpan delay)
    {
        ArgumentOutOfRangeException.ThrowIfLessThan(attempts, 1);
        bool isLeft = attempts < MaxAttempts;
        delay = isLeft ? _ceilings[attempts - 1] * random() : TimeSpan.Zero;
        return isLeft;
    }

    /// <summary>For an outage. The waits grow to the last ceiling and never end.</summary>
    public TimeSpan GetOutageDelay(int checks)
        => _ceilings[Math.Clamp(checks, 0, _ceilings.Length - 1)] * random();
}
