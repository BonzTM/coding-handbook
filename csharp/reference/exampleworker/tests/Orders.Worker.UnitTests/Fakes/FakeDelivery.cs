using System.Text;

using Orders.Worker.Core.Messaging;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>A delivery that records how it was settled.</summary>
internal sealed class FakeDelivery(string body) : Delivery(Encoding.UTF8.GetBytes(body))
{
    public List<string> Settlements { get; } = [];

    /// <summary>True simulates a broker that is gone when the worker settles.</summary>
    public bool IsBrokerDown { get; init; }

    public TimeSpan? ReturnDelay { get; private set; }

    public override Task AcknowledgeAsync(CancellationToken cancellationToken)
    {
        ObjectDisposedException.ThrowIf(IsBrokerDown, this);
        Settlements.Add("acknowledged");
        return Task.CompletedTask;
    }

    public override Task ReturnAsync(TimeSpan delay, CancellationToken cancellationToken)
    {
        Settlements.Add("returned");
        ReturnDelay = delay;
        return Task.CompletedTask;
    }
}
