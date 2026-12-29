using System.Text;

using Orders.Worker.Core.Messaging;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>A delivery that records how it was settled.</summary>
internal sealed class FakeDelivery(string body, int attempt = 1) : Delivery(Encoding.UTF8.GetBytes(body), attempt)
{
    public List<string> Settlements { get; } = [];

    public TimeSpan? RetryDelay { get; private set; }

    public override Task AcknowledgeAsync(CancellationToken cancellationToken)
    {
        Settlements.Add("acknowledged");
        return Task.CompletedTask;
    }

    public override Task RetryAsync(TimeSpan delay, CancellationToken cancellationToken)
    {
        Settlements.Add("retried");
        RetryDelay = delay;
        return Task.CompletedTask;
    }
}
