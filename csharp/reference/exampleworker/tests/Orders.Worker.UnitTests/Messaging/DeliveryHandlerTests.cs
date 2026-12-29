using System.Text.Json.Nodes;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.UnitTests.Fakes;

using Xunit;

namespace Orders.Worker.UnitTests.Messaging;

/// <summary>Which failure becomes a retry, which a dead letter, and when a message is acknowledged.</summary>
public sealed class DeliveryHandlerTests : IDisposable
{
    private readonly HandlerHarness _harness = new();

    private static string ValidBody => FixtureShape.Load("event.json").GetRawText();

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public async Task AppliedEventAndDuplicate_AreAcknowledged(bool applied)
    {
        _harness.Shipments.Result = _ => Task.FromResult(applied);

        var delivery = await HandleAsync(ValidBody);

        Assert.Equal(["acknowledged"], delivery.Settlements);
        Assert.Equal("applied", Outcome());
    }

    [Fact]
    public async Task InvalidBody_IsDeadLetteredAtOnce()
    {
        var delivery = await HandleAsync("not an event");

        AssertDeadLetter(delivery, DeadLetterClass.Invalid, attempts: 1);
    }

    [Fact]
    public async Task UnknownEventType_IsInvalid()
    {
        var json = JsonNode.Parse(ValidBody)!;
        json["type"] = "orders.order.renamed.v1";

        var delivery = await HandleAsync(json.ToJsonString());

        AssertDeadLetter(delivery, DeadLetterClass.Invalid, attempts: 1);
    }

    [Fact]
    public async Task RejectedEvent_IsPermanent()
    {
        _harness.Shipments.Result = _ => throw new RejectedEventException("The order already has a shipment.");

        var delivery = await HandleAsync(ValidBody);

        AssertDeadLetter(delivery, DeadLetterClass.Permanent, attempts: 1);
    }

    [Theory]
    [InlineData(0, 0.5)]
    [InlineData(3, 30)]
    public async Task OtherFailure_IsRetriedByTheBroker(int priorAttempts, double expectedDelaySeconds)
    {
        _harness.Failures.PriorAttempts = priorAttempts;
        _harness.Shipments.Result = _ => throw new InvalidOperationException("a bug");

        var delivery = await HandleAsync(ValidBody);

        Assert.Equal(["returned"], delivery.Settlements);
        Assert.Equal(expectedDelaySeconds, delivery.ReturnDelay?.TotalSeconds);
        Assert.Empty(_harness.Failures.Letters);
    }

    [Fact]
    public async Task FifthFailure_IsExhausted()
    {
        _harness.Failures.PriorAttempts = RetryPolicy.MaxAttempts - 1;
        _harness.Shipments.Result = _ => throw new InvalidOperationException("a bug");

        var delivery = await HandleAsync(ValidBody);

        AssertDeadLetter(delivery, DeadLetterClass.Exhausted, attempts: RetryPolicy.MaxAttempts);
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

    [Fact]
    public async Task HangingStore_IsAnOutage_AndNotAnAttempt()
    {
        _harness.Failures.IsUp = false;

        var delivery = await HandleHangingAsync();

        AssertOutage(delivery);
    }

    [Fact]
    public async Task InvalidMessage_DuringAnOutage_ComesBack()
    {
        _harness.Failures.IsUp = false;

        AssertOutage(await HandleAsync("not an event"));
    }

    [Fact]
    public async Task RefusedDeadLetter_IsNotAcknowledged()
    {
        _harness.Failures.RefusesLetters = true;

        var delivery = await HandleAsync("not an event");

        Assert.Equal(["returned"], delivery.Settlements);
        Assert.Equal("outage", Outcome());
    }

    [Fact]
    public async Task OutgoingEvent_KeepsTheTenantAndNamesTheShipment()
    {
        await HandleAsync(ValidBody);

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
        var handling = HandleAsync(ValidBody);
        await started.Task.WaitAsync(TestContext.Current.CancellationToken);
        _harness.Time.Advance(DeliveryHandler.AttemptTimeout);
        return await handling;
    }

    private void AssertOutage(FakeDelivery delivery)
    {
        Assert.Equal(["returned"], delivery.Settlements);
        Assert.Equal(0, _harness.Failures.CountedAttempts);
        Assert.Empty(_harness.Failures.Letters);
        Assert.Equal("outage", Outcome());
    }

    private void AssertDeadLetter(FakeDelivery delivery, DeadLetterClass expected, int attempts)
    {
        var letter = Assert.Single(_harness.Failures.Letters);
        Assert.Equal((expected, attempts), (letter.Class, letter.Attempts));
        Assert.True(letter.Body.Span.SequenceEqual(delivery.Body.Span));
        Assert.Equal(["acknowledged"], delivery.Settlements);
        Assert.Equal("dead_lettered", Outcome());
    }

    private object? Outcome() => _harness.Durations.LastMeasurement?.Tags["outcome"];
}
