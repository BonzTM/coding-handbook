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

/// <summary>Keeps attempts and dead letters like the real store.</summary>
internal sealed class FakeDeliveryStore : IDeliveryStore
{
    private readonly Dictionary<string, int> _attempts = [];

    public List<DeadLetter> Letters { get; } = [];

    /// <summary>False simulates an outage: every call fails.</summary>
    public bool IsUp { get; set; } = true;

    /// <summary>True simulates a store that answers the check and refuses a dead letter.</summary>
    public bool RefusesLetters { get; set; }

    public HashSet<string> Processed { get; } = [];

    /// <summary>The number of times that the worker asked whether the store answers.</summary>
    public int Checks { get; private set; }

    public int AttemptsOf(string eventId) => _attempts.GetValueOrDefault(eventId);

    public void SetAttempts(string eventId, int attempts) => _attempts[eventId] = attempts;

    public Task<bool> IsAvailableAsync(CancellationToken cancellationToken)
    {
        Checks++;
        return Task.FromResult(IsUp);
    }

    public Task<int> BeginAttemptAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        ThrowWhen(!IsUp);
        _attempts[received.Id] = AttemptsOf(received.Id) + 1;
        return Task.FromResult(Processed.Contains(received.Id) ? 0 : _attempts[received.Id]);
    }

    public Task TakeBackAttemptAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        ThrowWhen(!IsUp);
        _attempts[received.Id]--;
        return Task.CompletedTask;
    }

    public Task AddDeadLetterAsync(DeadLetter letter, CancellationToken cancellationToken)
    {
        ThrowWhen(!IsUp || RefusesLetters);
        Letters.Add(letter);
        return Task.CompletedTask;
    }

    private static void ThrowWhen(bool isBroken)
    {
        if (isBroken)
        {
            throw new InvalidOperationException("The store does not answer.");
        }
    }
}
