using System.Diagnostics.Metrics;

using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Diagnostics.HealthChecks;
using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Options;

using NATS.Client.Core;
using NATS.Client.JetStream;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Health;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.Infrastructure.Telemetry;

using Xunit;

namespace Orders.Worker.IntegrationTests;

/// <summary>The broker rules that a fake cannot prove: settlement, delayed redelivery and the complete path.</summary>
[Collection(WorkerFixture.SharedStream)]
public sealed class NatsBrokerTests(WorkerFixture fixture)
{
    private readonly string _consumer = $"test-{Guid.NewGuid():N}";

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task ReturnedMessage_IsDeliveredAgain_BeforeAnyOther()
    {
        await using var broker = fixture.CreateBroker(_consumer);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        var (first, second) = (Events.Placed(), Events.Placed());
        await PublishAfterStartAsync(broker, deliveries, first, second);

        Assert.Equal(first.Id, Id(deliveries.Current));
        await deliveries.Current.ReturnAsync(TimeSpan.FromMilliseconds(200), Token);
        await deliveries.MoveNextAsync();
        Assert.Equal(first.Id, Id(deliveries.Current));
        var held = await broker.MeasureAsync(Token);
        await deliveries.Current.AcknowledgeAsync(Token);
        await deliveries.MoveNextAsync();
        Assert.Equal(second.Id, Id(deliveries.Current));
        await deliveries.Current.AcknowledgeAsync(Token);

        Assert.Equal(2, held.Messages);
        Assert.InRange(held.Oldest!.Value, DateTimeOffset.UtcNow.AddMinutes(-5), DateTimeOffset.UtcNow);
        Assert.Equal(new Backlog(0, null), await broker.MeasureAsync(Token));
    }

    [Fact]
    public async Task Publish_OfTheSameEventTwice_IsStoredOnce()
    {
        await using var broker = fixture.CreateBroker(_consumer);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        var placed = Events.Placed();

        await PublishAfterStartAsync(broker, deliveries, placed, placed);

        await deliveries.Current.AcknowledgeAsync(Token);
        Assert.Equal(0, (await broker.MeasureAsync(Token)).Messages);
    }

    /// <summary>
    /// The connection stays open when the consumer is missing or gone. The worker then
    /// receives nothing, and must not look healthy.
    /// </summary>
    [Fact]
    public async Task Readiness_NeedsAConsumerThatCanReceive()
    {
        await using var broker = fixture.CreateBroker(_consumer);
        var readiness = new BrokerReadinessCheck(broker);
        var before = await readiness.CheckHealthAsync(new HealthCheckContext(), Token);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        await PublishAfterStartAsync(broker, deliveries, Events.Placed());
        await deliveries.Current.AcknowledgeAsync(Token);
        var receiving = await readiness.CheckHealthAsync(new HealthCheckContext(), Token);

        await using var connection = new NatsConnection(new NatsOpts { Url = fixture.NatsServers });
        await new NatsJSContext(connection).DeleteConsumerAsync("EVENTS", _consumer, Token);
        await Assert.ThrowsAnyAsync<NatsException>(async () => await deliveries.MoveNextAsync());
        var gone = await readiness.CheckHealthAsync(new HealthCheckContext(), Token);

        Assert.True(await broker.IsReachableAsync(Token));
        Assert.Equal(
            [HealthStatus.Unhealthy, HealthStatus.Healthy, HealthStatus.Unhealthy],
            [before.Status, receiving.Status, gone.Status]);
    }

    /// <summary>The rule for the address is worth nothing if the client falls back to plaintext.</summary>
    [Fact]
    public async Task TlsAddress_RefusesAServerWithoutTls()
    {
        await using var broker = new NatsBroker(Options.Create(new BrokerOptions
        {
            Servers = fixture.NatsServers.Replace("nats://", "tls://", StringComparison.Ordinal),
            Consumer = _consumer,
        }));

        await Assert.ThrowsAnyAsync<NatsException>(() => broker.IsReachableAsync(Token));
    }

    [Fact]
    public async Task EventOverTheLimitOfTheServer_IsRefused()
    {
        await using var broker = fixture.CreateBroker(_consumer);
        Assert.True(await broker.IsReachableAsync(Token));

        await Assert.ThrowsAsync<EventRefusedException>(
            () => broker.PublishAsync("large", OrderPlaced.EventType, new byte[2 * 1024 * 1024], Token));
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
        Assert.Equal(0, (await broker.MeasureAsync(Token)).Messages);
        await using var db = WorkerFixture.CreateContext(database);
        Assert.NotNull((await db.OutboxMessages.SingleAsync(Token)).SentAt);
    }

    /// <summary>The database works and refuses this one event, each time.</summary>
    [Fact]
    public async Task RefusedEvent_IsExhausted_AndTheNextOneIsApplied()
    {
        string database = await fixture.CreateDatabaseAsync(Token);
        await using var setup = fixture.CreateOwnerContext(database);
        await setup.Database.ExecuteSqlAsync($"ALTER TABLE shipments ADD CHECK (order_id <> 'poison')", Token);
        await using var broker = fixture.CreateBroker(_consumer);
        await using var services = CreateServices(database, broker);
        await using var deliveries = broker.ReadAllAsync(Token).GetAsyncEnumerator(Token);
        await PublishAfterStartAsync(broker, deliveries, Events.Placed("poison"), Events.Placed());
        var handler = services.GetRequiredService<DeliveryHandler>();

        string[] outcomes = new string[RetryPolicy.MaxAttempts + 1];
        for (int i = 0; i < outcomes.Length; i++)
        {
            outcomes[i] = (await handler.HandleAsync(deliveries.Current)).Outcome;
            await (i < outcomes.Length - 1 ? deliveries.MoveNextAsync() : ValueTask.FromResult(true));
        }

        Assert.Equal(["retried", "retried", "retried", "retried", "dead_lettered", "applied"], outcomes);
        Assert.Equal(5, (await setup.DeadLetters.SingleAsync(Token)).Attempts);
    }

    private static string Id(Delivery delivery) => CloudEvent.Parse(delivery.Body.Span).Id;

    private static ServiceProvider CreateServices(string database, NatsBroker broker)
        => new ServiceCollection()
            .AddMetrics()
            .AddSingleton(TimeProvider.System)
            .AddSingleton<IEventPublisher>(broker)
            .AddScoped(_ => WorkerFixture.CreateContext(database))
            .AddSingleton(_ => WorkerFixture.CreatePing(database))
            .AddSingleton(new ConsumerName("orders-worker"))
            .AddScoped<IShipmentStore, ShipmentStore>()
            .AddScoped<IDeliveryStore, DeliveryStore>()
            .AddScoped<ShipmentRequester>()
            .AddScoped<OutboxRelay>()
            .AddSingleton(provider => new DeliveryHandler(
                provider.GetRequiredService<IServiceScopeFactory>(),
                new RetryPolicy(() => 0),
                new WorkerMetrics(provider.GetRequiredService<IMeterFactory>(), new OutageState(), TimeProvider.System),
                new AuditLogger(NullLoggerFactory.Instance),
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
        while (await TryMeasureAsync(broker) is null)
        {
            await Task.Delay(TimeSpan.FromMilliseconds(20), Token);
        }

        foreach (var item in events)
        {
            await broker.PublishAsync(item.Id, item.Type, item.ToJson(), Token);
        }

        await next;
        while (Id(deliveries.Current) != events[0].Id)
        {
            await deliveries.Current.AcknowledgeAsync(Token);
            await deliveries.MoveNextAsync();
        }
    }

    private static async Task<Backlog?> TryMeasureAsync(NatsBroker broker)
    {
        try
        {
            return await broker.MeasureAsync(Token);
        }
        catch (NATS.Client.JetStream.NatsJSApiException)
        {
            return null; // The consumer does not exist yet.
        }
    }
}
