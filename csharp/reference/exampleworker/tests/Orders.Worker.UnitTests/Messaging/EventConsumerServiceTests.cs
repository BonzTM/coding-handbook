using System.Runtime.CompilerServices;
using System.Threading.Channels;

using Microsoft.Extensions.Logging.Abstractions;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.UnitTests.Fakes;

using Xunit;

namespace Orders.Worker.UnitTests.Messaging;

/// <summary>The stop order of a worker: take no new message, and finish the one in progress.</summary>
public sealed class EventConsumerServiceTests : IDisposable
{
    private readonly HandlerHarness _harness = new();
    private readonly ChannelSource _source = new();

    [Fact]
    public async Task Stop_FinishesTheMessageInProgress_AndTakesNoOther()
    {
        var token = TestContext.Current.CancellationToken;
        var started = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        _harness.Shipments.Result = _ =>
        {
            started.SetResult();
            return release.Task;
        };
        var first = new FakeDelivery(TestEvents.Placed("first"));
        var second = new FakeDelivery(TestEvents.Placed("second"));
        _source.Add(first);
        _source.Add(second);
        using var service = CreateService();
        await service.StartAsync(token);
        await started.Task.WaitAsync(token);

        var stop = service.StopAsync(token);
        Assert.False(stop.IsCompleted);
        release.SetResult(true);
        await stop;

        Assert.Equal(["acknowledged"], first.Settlements);
        Assert.Empty(second.Settlements);
    }

    [Fact]
    public async Task BrokerFailure_RestartsTheLoop()
    {
        var token = TestContext.Current.CancellationToken;
        var delivery = new FakeDelivery(TestEvents.Placed());
        _source.FailOnce(delivery);
        using var service = CreateService();
        await service.StartAsync(token);

        await WaitUntilAsync(() => delivery.Settlements.Count > 0, step: TimeSpan.FromSeconds(1));
        await service.StopAsync(token);
        Assert.Equal(["acknowledged"], delivery.Settlements);
    }

    /// <summary>
    /// The store stays down for much longer than the complete retry schedule, and
    /// messages keep arriving (platform/events.md, Verification And Proof).
    /// </summary>
    [Fact]
    public async Task LongOutage_CreatesNoDeadLetter_AndEveryMessageIsProcessedAfterwards()
    {
        const int Messages = 60;
        var token = TestContext.Current.CancellationToken;
        _harness.Shipments.Result = _ =>
        {
            _harness.Deliveries.IsUp = false; // The first attempt meets the outage.
            throw new InvalidOperationException("connection lost");
        };
        using var service = CreateService();
        await service.StartAsync(token);
        for (int minute = 0; minute < Messages; minute++)
        {
            int checks = _harness.Deliveries.Checks;
            _source.Add(new FakeDelivery(TestEvents.Placed($"event-{minute}")));
            await WaitUntilAsync(() => _harness.Deliveries.Checks > checks, step: TimeSpan.FromMinutes(1));
        }

        await WaitUntilAsync(() => _harness.Outage.IsActive);
        int fetchedDuringOutage = _source.Fetched;
        _harness.Shipments.Result = _ => Task.FromResult(true);
        _harness.Deliveries.IsUp = true;
        await WaitUntilAsync(() => _source.Acknowledged == Messages, step: TimeSpan.FromSeconds(1));
        await service.StopAsync(token);

        Assert.Equal(1, fetchedDuringOutage);
        Assert.Empty(_harness.Deliveries.Letters);
        Assert.Equal(1, _harness.Deliveries.AttemptsOf("event-0")); // Only the attempt that succeeded.
        Assert.False(_harness.Outage.IsActive);
    }

    /// <summary>One event that the database always refuses must not look like an outage.</summary>
    [Fact]
    public async Task EventThatAlwaysCausesAStorageError_IsExhausted_AndLaterEventsContinue()
    {
        var token = TestContext.Current.CancellationToken;
        _harness.Shipments.Result = _ => _harness.Shipments.Added[^1].Received.Id == "poison"
            ? throw new InvalidOperationException("violates check constraint")
            : Task.FromResult(true);
        _source.Add(new FakeDelivery(TestEvents.Placed("poison")));
        _source.Add(new FakeDelivery(TestEvents.Placed("later")));
        using var service = CreateService();
        await service.StartAsync(token);

        await WaitUntilAsync(() => _source.Acknowledged == 2, step: TimeSpan.FromSeconds(1));
        await service.StopAsync(token);

        var letter = Assert.Single(_harness.Deliveries.Letters);
        Assert.Equal((DeadLetterClass.Exhausted, RetryPolicy.MaxAttempts), (letter.Class, letter.Attempts));
        Assert.Equal(1, _harness.Deliveries.AttemptsOf("later"));
        Assert.False(_harness.Outage.IsActive);
    }

    [Fact]
    public async Task StoreThatRefusesWrites_CausesNoBusyLoop()
    {
        var token = TestContext.Current.CancellationToken;
        _harness.Deliveries.RefusesLetters = true;
        _source.Add(new FakeDelivery("not an event"));
        using var service = CreateService();
        var start = _harness.Time.GetUtcNow();
        await service.StartAsync(token);

        await WaitUntilAsync(() => _source.Fetched == 6, step: TimeSpan.FromSeconds(1));
        await service.StopAsync(token);

        // Half of 1, 4, 16, 60 and 60 seconds.
        Assert.True(_harness.Time.GetUtcNow() - start >= TimeSpan.FromSeconds(70));
    }

    public void Dispose() => _harness.Dispose();

    /// <summary>Moves the clock by <paramref name="step"/> until the loop, which runs on other threads, reacts.</summary>
    private async Task WaitUntilAsync(Func<bool> condition, TimeSpan step = default)
    {
        while (!condition())
        {
            TestContext.Current.CancellationToken.ThrowIfCancellationRequested();
            _harness.Time.Advance(step);
            await Task.Yield();
        }
    }

    private EventConsumerService CreateService() => new(
        _source,
        _harness.Handler,
        _harness.Scopes,
        _harness.Retries,
        _harness.Outage,
        _harness.Time,
        NullLogger<EventConsumerService>.Instance);

    /// <summary>A broker in memory: it delivers a returned message again.</summary>
    private sealed class ChannelSource : IMessageSource
    {
        private readonly Channel<FakeDelivery> _deliveries = Channel.CreateUnbounded<FakeDelivery>();
        private bool _fails;

        public int Fetched { get; private set; }

        public int Acknowledged { get; private set; }

        public void Add(FakeDelivery delivery) => Assert.True(_deliveries.Writer.TryWrite(delivery));

        public void FailOnce(FakeDelivery next)
        {
            _fails = true;
            Add(next);
        }

        public async IAsyncEnumerable<Delivery> ReadAllAsync(
            [EnumeratorCancellation] CancellationToken cancellationToken)
        {
            if (_fails)
            {
                _fails = false;
                throw new InvalidOperationException("connection lost");
            }

            while (true)
            {
                cancellationToken.ThrowIfCancellationRequested();
                var delivery = await _deliveries.Reader.ReadAsync(cancellationToken);
                Fetched++;
                yield return delivery;
                if (delivery.Settlements[^1] == "returned")
                {
                    Add(delivery);
                }
                else
                {
                    Acknowledged++;
                }
            }
        }

        public Task<Backlog> MeasureAsync(CancellationToken cancellationToken)
            => Task.FromResult(new Backlog(0, null));
    }
}
