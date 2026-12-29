using Orders.Worker.Infrastructure;

namespace Orders.Worker;

/// <summary>`--redrive class` for an operator (platform/events.md, Retry And Dead Letters).</summary>
internal static class RedriveCommand
{
    /// <summary>Returns 1 when a letter stayed, so that a Job or a script cannot miss it.</summary>
    public static async Task<int> RunAsync(IHost host, string deadLetterClass)
    {
        var result = await host.RedriveDeadLettersAsync(deadLetterClass);
        foreach (string letter in result.Remaining)
        {
            await Console.Error.WriteLineAsync($"not redriven: {letter}");
        }

        if (result.IsStopped)
        {
            await Console.Error.WriteLineAsync("stopped: the database or the broker does not answer");
        }

        await Console.Out.WriteLineAsync($"redriven: {result.Applied}, not redriven: {result.Remaining.Count}");
        return result.Remaining.Count == 0 ? 0 : 1;
    }
}
