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
    [InlineData(1, 0.5)]
    [InlineData(4, 30)]
    public async Task OtherFailure_IsRetriedByTheBroker(int attempt, double expectedDelaySeconds)
    {
        _harness.Shipments.Result = _ => throw new InvalidOperationException("no database");

        var delivery = await HandleAsync(ValidBody, attempt);

        Assert.Equal(["retried"], delivery.Settlements);
        Assert.Equal(expectedDelaySeconds, delivery.RetryDelay?.TotalSeconds);
        Assert.Empty(_harness.DeadLetters.Letters);
    }

    [Fact]
    public async Task LastFailure_IsExhausted()
    {
        _harness.Shipments.Result = _ => throw new InvalidOperationException("no database");

        var delivery = await HandleAsync(ValidBody, RetryPolicy.MaxAttempts);

        AssertDeadLetter(delivery, DeadLetterClass.Exhausted, attempts: RetryPolicy.MaxAttempts);
    }

    [Theory]
    [InlineData(1, "retried")]
    [InlineData(5, "acknowledged")]
    public async Task HangingAttempt_EndsAtTheTimeout_AndCounts(int attempt, string settlement)
    {
        var started = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        _harness.Shipments.Result = async token =>
        {
            started.SetResult();
            await Task.Delay(Timeout.Infinite, token);
            return true;
        };

        var handling = HandleAsync(ValidBody, attempt);
        await started.Task.WaitAsync(TestContext.Current.CancellationToken);
        _harness.Time.Advance(DeliveryHandler.AttemptTimeout);
        var delivery = await handling;

        Assert.Equal([settlement], delivery.Settlements);
        Assert.Equal(attempt == 5, _harness.DeadLetters.Letters is [{ Class: DeadLetterClass.Exhausted }]);
    }

    [Fact]
    public async Task FailedDeadLetterWrite_IsNotAcknowledged()
    {
        _harness.DeadLetters.IsBroken = true;

        var delivery = await HandleAsync("not an event");

        Assert.Equal(["retried"], delivery.Settlements);
        Assert.Equal(RetryPolicy.LongestDelay, delivery.RetryDelay);
        Assert.Equal("dead_letter_failed", Outcome());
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

    private async Task<FakeDelivery> HandleAsync(string body, int attempt = 1)
    {
        var delivery = new FakeDelivery(body, attempt);
        await _harness.Handler.HandleAsync(delivery);
        return delivery;
    }

    private void AssertDeadLetter(FakeDelivery delivery, DeadLetterClass expected, int attempts)
    {
        var letter = Assert.Single(_harness.DeadLetters.Letters);
        Assert.Equal((expected, attempts), (letter.Class, letter.Attempts));
        Assert.True(letter.Body.Span.SequenceEqual(delivery.Body.Span));
        Assert.Equal(["acknowledged"], delivery.Settlements);
        Assert.Equal("dead_lettered", Outcome());
    }

    private object? Outcome() => Assert.Single(_harness.Durations.GetMeasurementSnapshot()).Tags["outcome"];
}
