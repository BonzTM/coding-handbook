using System.Diagnostics.Metrics;

using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging.Abstractions;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.Infrastructure.Telemetry;

using Xunit;

namespace Orders.Worker.IntegrationTests;

/// <summary>The broker rules that a fake cannot prove: settlement, delayed redelivery and the complete path.</summary>
public sealed class NatsBrokerTests(WorkerFixture fixture)
{
    private readonly string _consumer = $"test-{Guid.NewGuid():N}";

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Retry_IsDeliveredAgain_WithTheNextAttempt_BeforeAnyOther()
    {
        await using var broker = fixture.CreateBroker(_consumer);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        var (first, second) = (Events.Placed(), Events.Placed());
        await PublishAfterStartAsync(broker, deliveries, first, second);

        Assert.Equal((first.Id, 1), Describe(deliveries.Current));
        await deliveries.Current.RetryAsync(TimeSpan.FromMilliseconds(200), Token);
        await deliveries.MoveNextAsync();
        Assert.Equal((first.Id, 2), Describe(deliveries.Current));
        await deliveries.Current.AcknowledgeAsync(Token);
        await deliveries.MoveNextAsync();
        Assert.Equal((second.Id, 1), Describe(deliveries.Current));
        await deliveries.Current.AcknowledgeAsync(Token);
        Assert.Equal(0, await broker.CountPendingAsync(Token));
    }

    [Fact]
    public async Task Publish_OfTheSameEventTwice_IsStoredOnce()
    {
        await using var broker = fixture.CreateBroker(_consumer);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        var placed = Events.Placed();

        await PublishAfterStartAsync(broker, deliveries, placed, placed);

        await deliveries.Current.AcknowledgeAsync(Token);
        Assert.Equal(0, await broker.CountPendingAsync(Token));
    }

    [Fact]
    public async Task Event_TravelsFromTheBrokerThroughTheDatabaseToTheBroker()
    {
        string database = await fixture.CreateDatabaseAsync(Token);
        await using var broker = fixture.CreateBroker(_consumer);
        await using var services = CreateServices(database, broker);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        await PublishAfterStartAsync(broker, deliveries, Events.Placed());

        await services.GetRequiredService<DeliveryHandler>().HandleAsync(deliveries.Current);
        await using var scope = services.CreateAsyncScope();
        var relayed = await scope.ServiceProvider.GetRequiredService<OutboxRelay>().PublishPendingAsync(Token);

        Assert.Equal((1, null), (relayed.Sent, relayed.Failure));
        Assert.Equal(0, await broker.CountPendingAsync(Token));
        await using var db = WorkerFixture.CreateContext(database);
        Assert.NotNull((await db.OutboxMessages.SingleAsync(Token)).SentAt);
    }

    private static (string Id, int Attempt) Describe(Delivery delivery)
        => (CloudEvent.Parse(delivery.Body.Span).Id, delivery.Attempt);

    private static ServiceProvider CreateServices(string database, NatsBroker broker)
        => new ServiceCollection()
            .AddMetrics()
            .AddSingleton(TimeProvider.System)
            .AddSingleton<IEventPublisher>(broker)
            .AddScoped(_ => WorkerFixture.CreateContext(database))
            .AddScoped<IShipmentStore, ShipmentStore>()
            .AddScoped<IDeadLetterStore, DeadLetterStore>()
            .AddScoped<ShipmentRequester>()
            .AddScoped<OutboxRelay>()
            .AddSingleton(provider => new DeliveryHandler(
                provider.GetRequiredService<IServiceScopeFactory>(),
                new RetryPolicy(() => 0),
                new WorkerMetrics(provider.GetRequiredService<IMeterFactory>()),
                TimeProvider.System,
                NullLogger<DeliveryHandler>.Instance))
            .BuildServiceProvider();

    /// <summary>
    /// The first read creates the stream and the consumer. The stream is shared, so
    /// the consumer first takes the events of the other tests.
    /// </summary>
    private static async Task PublishAfterStartAsync(
        NatsBroker broker, IAsyncEnumerator<Delivery> deliveries, params CloudEvent[] events)
    {
        var next = deliveries.MoveNextAsync();
        while (await TryCountPendingAsync(broker) is null)
        {
            await Task.Delay(TimeSpan.FromMilliseconds(20), Token);
        }

        foreach (var item in events)
        {
            await broker.PublishAsync(item.Id, item.Type, item.ToJson(), Token);
        }

        await next;
        while (Describe(deliveries.Current).Id != events[0].Id)
        {
            await deliveries.Current.AcknowledgeAsync(Token);
            await deliveries.MoveNextAsync();
        }
    }

    private static async Task<long?> TryCountPendingAsync(NatsBroker broker)
    {
        try
        {
            return await broker.CountPendingAsync(Token);
        }
        catch (NATS.Client.JetStream.NatsJSApiException)
        {
            return null; // The consumer does not exist yet.
        }
    }
}
