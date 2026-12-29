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

    private static string ValidBody => FixtureShape.Load("event.json").GetRawText();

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
        var first = new FakeDelivery(ValidBody);
        var second = new FakeDelivery(ValidBody);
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
        var delivery = new FakeDelivery(ValidBody);
        _source.FailOnce(delivery);
        using var service = CreateService();
        await service.StartAsync(token);

        while (delivery.Settlements.Count == 0)
        {
            token.ThrowIfCancellationRequested();
            _harness.Time.Advance(TimeSpan.FromSeconds(1));
            await Task.Yield();
        }

        await service.StopAsync(token);
        Assert.Equal(["acknowledged"], delivery.Settlements);
    }

    public void Dispose() => _harness.Dispose();

    private EventConsumerService CreateService() => new(
        _source, _harness.Handler, _harness.Time, NullLogger<EventConsumerService>.Instance);

    private sealed class ChannelSource : IMessageSource
    {
        private readonly Channel<Delivery> _deliveries = Channel.CreateUnbounded<Delivery>();
        private bool _fails;

        public void Add(Delivery delivery) => Assert.True(_deliveries.Writer.TryWrite(delivery));

        public void FailOnce(Delivery next)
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
                yield return await _deliveries.Reader.ReadAsync(cancellationToken);
            }
        }

        public Task<long> CountPendingAsync(CancellationToken cancellationToken) => Task.FromResult(0L);
    }
}
