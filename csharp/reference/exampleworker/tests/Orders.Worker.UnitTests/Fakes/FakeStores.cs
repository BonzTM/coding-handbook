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

internal sealed class FakeFailureStore : IFailureStore
{
    private readonly Dictionary<string, int> _attempts = [];

    public List<DeadLetter> Letters { get; } = [];

    /// <summary>False simulates an outage: no check, no count and no write succeeds.</summary>
    public bool IsUp { get; set; } = true;

    /// <summary>True simulates a store that answers the check and refuses the write.</summary>
    public bool RefusesLetters { get; set; }

    /// <summary>Attempts that an earlier process counted.</summary>
    public int PriorAttempts { get; set; }

    public int CountedAttempts => _attempts.Values.Sum();

    public int Checks { get; private set; }

    public Task<bool> IsAvailableAsync(CancellationToken cancellationToken)
    {
        Checks++;
        return Task.FromResult(IsUp);
    }

    public Task<int> CountAttemptAsync(ReadOnlyMemory<byte> body, CancellationToken cancellationToken)
    {
        ThrowWhen(!IsUp);
        string key = Convert.ToHexString(body.Span);
        _attempts[key] = _attempts.GetValueOrDefault(key) + 1;
        return Task.FromResult(PriorAttempts + _attempts[key]);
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
            throw new InvalidOperationException("The failure store does not answer.");
        }
    }
}
