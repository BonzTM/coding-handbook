using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.UnitTests.Fakes;

using Xunit;

namespace Orders.Worker.UnitTests.Messaging;

/// <summary>Which failure becomes a retry, a dead letter or an outage, and when a message is acknowledged.</summary>
public sealed class DeliveryHandlerTests : IDisposable
{
    private const string EventId = "event-1";

    private readonly HandlerHarness _harness = new();

    [Fact]
    public async Task AppliedEvent_IsAcknowledged_AndAudited()
    {
        var delivery = await HandleAsync(TestEvents.Placed());

        Assert.Equal(["acknowledged"], delivery.Settlements);
        Assert.Equal("applied", Outcome());
        var audit = Assert.Single(_harness.Logs.AuditRecords());
        Assert.Equal(
            ("/orders", "tenant-1", "shipments.create", "success"),
            (audit.Field("source"), audit.Field("tenant"), audit.Field("action"), audit.Field("result")));
    }

    /// <summary>An operator must find the event (platform/operations.md, Logs).</summary>
    [Theory]
    [InlineData(0, "event failed and will be retried")]
    [InlineData(4, "event dead-lettered")]
    public async Task RecordOfAFailure_NamesTheEvent(int priorAttempts, string message)
    {
        _harness.Deliveries.SetAttempts(EventId, priorAttempts);
        _harness.Shipments.Result = _ => throw new InvalidOperationException("a bug");

        await HandleAsync(TestEvents.Placed(change: json => json["subject"] = "order-7"));

        var record = Assert.Single(_harness.Logs.Snapshot(), record => record.Message == message);
        Assert.Equal(
            (EventId, "orders.order.placed.v1", "order-7"),
            (record.Field("event_id"), record.Field("event_type"), record.Field("event_subject")));
    }

    /// <summary>The change is committed. The next delivery is a duplicate, and nothing is an outage.</summary>
    [Fact]
    public async Task FailedAcknowledgement_IsCounted_AndTheResultStays()
    {
        var delivery = new FakeDelivery(TestEvents.Placed()) { IsBrokerDown = true };

        var result = await _harness.Handler.HandleAsync(delivery);

        Assert.Equal("applied", result.Outcome);
        Assert.Empty(delivery.Settlements);
        Assert.Equal(1, _harness.Unsettled.LastMeasurement?.Value);
    }

    [Fact]
    public async Task ProcessedEvent_IsAcknowledged_WithoutWork()
    {
        _harness.Deliveries.Processed.Add(EventId);

        var delivery = await HandleAsync(TestEvents.Placed());

        Assert.Equal(["acknowledged"], delivery.Settlements);
        Assert.Equal("duplicate", Outcome());
        Assert.Empty(_harness.Shipments.Added);
    }

    [Fact]
    public async Task InvalidBody_IsDeadLetteredAtOnce()
    {
        AssertDeadLetter(await HandleAsync("not an event"), DeadLetterClass.Invalid, attempts: 1);
    }

    /// <summary>A NUL character would break every write of the attempt, which looks like an outage.</summary>
    [Fact]
    public async Task ControlCharacter_IsInvalid()
    {
        var delivery = await HandleAsync(TestEvents.Placed(change: json => json["subject"] = "a\0b"));

        AssertDeadLetter(delivery, DeadLetterClass.Invalid, attempts: 1);
    }

    [Fact]
    public async Task UnknownEventType_IsInvalid()
    {
        var delivery = await HandleAsync(TestEvents.Placed(change: json => json["type"] = "orders.order.renamed.v1"));

        AssertDeadLetter(delivery, DeadLetterClass.Invalid, attempts: 1);
    }

    [Fact]
    public async Task RejectedEvent_IsPermanent()
    {
        _harness.Shipments.Result = _ => throw new RejectedEventException("The order already has a shipment.");

        AssertDeadLetter(await HandleAsync(TestEvents.Placed()), DeadLetterClass.Permanent, attempts: 1);
    }

    [Theory]
    [InlineData(0, 0.5)]
    [InlineData(3, 30)]
    public async Task OtherFailure_IsRetriedByTheBroker(int priorAttempts, double expectedDelaySeconds)
    {
        _harness.Deliveries.SetAttempts(EventId, priorAttempts);
        _harness.Shipments.Result = _ => throw new InvalidOperationException("a bug");

        var delivery = await HandleAsync(TestEvents.Placed());

        Assert.Equal(["returned"], delivery.Settlements);
        Assert.Equal(expectedDelaySeconds, delivery.ReturnDelay?.TotalSeconds);
        Assert.Empty(_harness.Deliveries.Letters);
    }

    [Fact]
    public async Task HangingMessage_EndsExhausted_AfterFiveAttempts()
    {
        FakeDelivery? last = null;
        for (int attempt = 0; attempt < RetryPolicy.MaxAttempts; attempt++)
        {
            last = await HandleHangingAsync();
        }

        AssertDeadLetter(last!, DeadLetterClass.Exhausted, attempts: RetryPolicy.MaxAttempts);
    }

    /// <summary>The count is stored before the work, so it survives the process.</summary>
    [Fact]
    public async Task MessageThatKilledTheProcessFiveTimes_IsNotTriedAgain()
    {
        _harness.Deliveries.SetAttempts(EventId, RetryPolicy.MaxAttempts);

        var delivery = await HandleAsync(TestEvents.Placed());

        AssertDeadLetter(delivery, DeadLetterClass.Exhausted, attempts: RetryPolicy.MaxAttempts);
        Assert.Empty(_harness.Shipments.Added);
    }

    [Fact]
    public async Task StoreThatStopsDuringTheAttempt_IsAnOutage()
    {
        _harness.Shipments.Result = _ =>
        {
            _harness.Deliveries.IsUp = false;
            throw new InvalidOperationException("connection lost");
        };
        var delivery = new FakeDelivery(TestEvents.Placed());

        var result = await _harness.Handler.HandleAsync(delivery);

        AssertOutage(delivery);
        Assert.Equal(EventId, result.Uncounted?.Id); // The consumer takes this count back later.
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public async Task StoreThatIsDownBefore_IsAnOutage(bool isValid)
    {
        _harness.Deliveries.IsUp = false;

        AssertOutage(await HandleAsync(isValid ? TestEvents.Placed() : "not an event"));
    }

    [Fact]
    public async Task RefusedDeadLetter_IsNotAcknowledged()
    {
        _harness.Deliveries.RefusesLetters = true;

        AssertOutage(await HandleAsync("not an event"));
    }

    [Fact]
    public async Task OutgoingEvent_KeepsTheTenantAndNamesTheShipment()
    {
        await HandleAsync(TestEvents.Placed());

        var (received, shipment, outgoing) = Assert.Single(_harness.Shipments.Added);
        Assert.Equal(received.TenantId, outgoing.TenantId);
        Assert.Equal(shipment.Id.ToString(), outgoing.Subject);
        Assert.Equal(shipment.OrderId, outgoing.Data.GetProperty("orderId").GetString());
        Assert.NotEqual(received.Id, outgoing.Id);
    }

    public void Dispose() => _harness.Dispose();

    private async Task<FakeDelivery> HandleAsync(string body)
    {
        var delivery = new FakeDelivery(body);
        await _harness.Handler.HandleAsync(delivery);
        return delivery;
    }

    /// <summary>One attempt that ends only through its timeout.</summary>
    private async Task<FakeDelivery> HandleHangingAsync()
    {
        var started = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        _harness.Shipments.Result = async token =>
        {
            started.SetResult();
            await Task.Delay(Timeout.Infinite, token);
            return true;
        };
        var handling = HandleAsync(TestEvents.Placed());
        await started.Task.WaitAsync(TestContext.Current.CancellationToken);
        _harness.Time.Advance(DeliveryHandler.AttemptTimeout);
        return await handling;
    }

    private void AssertOutage(FakeDelivery delivery)
    {
        Assert.Equal(["returned"], delivery.Settlements);
        Assert.Equal(TimeSpan.Zero, delivery.ReturnDelay);
        Assert.Empty(_harness.Deliveries.Letters);
        Assert.Equal("outage", Outcome());
    }

    private void AssertDeadLetter(FakeDelivery delivery, DeadLetterClass expected, int attempts)
    {
        var letter = Assert.Single(_harness.Deliveries.Letters);
        Assert.Equal((expected, attempts), (letter.Class, letter.Attempts));
        Assert.True(letter.Body.Span.SequenceEqual(delivery.Body.Span));
        Assert.Equal(["acknowledged"], delivery.Settlements);
        Assert.Equal("dead_lettered", Outcome());
    }

    private object? Outcome() => _harness.Durations.LastMeasurement?.Tags["outcome"];
}
