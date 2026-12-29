namespace Orders.Worker.Core.Messaging;

/// <summary>
/// The shared retry schedule (platform/events.md, Retry And Dead Letters): five
/// attempts, and a random wait from zero to the ceiling of each step.
/// </summary>
public sealed class RetryPolicy(Func<double> random)
{
    private static readonly TimeSpan[] _ceilings =
    [
        TimeSpan.FromSeconds(1), TimeSpan.FromSeconds(4), TimeSpan.FromSeconds(16), TimeSpan.FromSeconds(60),
    ];

    public static int MaxAttempts => _ceilings.Length + 1;

    public static TimeSpan LongestDelay => _ceilings[^1];

    /// <summary>False when <paramref name="attempt"/> was the last one.</summary>
    public bool TryGetDelay(int attempt, out TimeSpan delay)
    {
        ArgumentOutOfRangeException.ThrowIfLessThan(attempt, 1);
        if (attempt > _ceilings.Length)
        {
            delay = TimeSpan.Zero;
            return false;
        }

        delay = _ceilings[attempt - 1] * random();
        return true;
    }
}
