using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>A shipment store whose result a test sets.</summary>
internal sealed class FakeShipmentStore : IShipmentStore
{
    public Func<CancellationToken, Task<bool>> Result { get; set; } = _ => Task.FromResult(true);

    public List<(CloudEvent Received, Shipment Shipment, CloudEvent Outgoing)> Added { get; } = [];

    public Task<bool> AddAsync(
        CloudEvent received, Shipment shipment, CloudEvent outgoing, CancellationToken cancellationToken)
    {
        Added.Add((received, shipment, outgoing));
        return Result(cancellationToken);
    }
}

internal sealed class FakeDeadLetterStore : IDeadLetterStore
{
    public List<DeadLetter> Letters { get; } = [];

    public bool IsBroken { get; set; }

    public Task AddAsync(DeadLetter letter, CancellationToken cancellationToken)
    {
        if (IsBroken)
        {
            throw new InvalidOperationException("The dead-letter store does not answer.");
        }

        Letters.Add(letter);
        return Task.CompletedTask;
    }
}
