using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data.Configurations;
using Orders.Worker.Infrastructure.Telemetry;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>What the consumer does next.</summary>
internal enum DeliveryResult
{
    Unknown = 0,

    /// <summary>The message is settled, or the broker delivers it again later.</summary>
    Settled = 1,

    /// <summary>The store does not answer. The message went back, and nothing was counted.</summary>
    Outage = 2,
}

/// <summary>
/// Handles and settles one delivery (platform/events.md, Consume). It
/// acknowledges only after the result is durable: a commit, or a stored dead
/// letter.
/// </summary>
internal sealed partial class DeliveryHandler(
    IServiceScopeFactory scopes,
    RetryPolicy retries,
    WorkerMetrics metrics,
    TimeProvider time,
    ILogger<DeliveryHandler> logger)
{
    public static readonly TimeSpan AttemptTimeout = TimeSpan.FromSeconds(10);

    private const string Outage = "outage";

    private static readonly TimeSpan _settleTimeout = TimeSpan.FromSeconds(5);

    /// <summary>
    /// It takes no shutdown token. The two timeouts bound it inside the shutdown
    /// budget, so a stopping worker finishes the message that it holds.
    /// </summary>
    public async Task<DeliveryResult> HandleAsync(Delivery delivery)
    {
        ArgumentNullException.ThrowIfNull(delivery);
        long start = time.GetTimestamp();
        var failure = await TryApplyAsync(delivery).ConfigureAwait(false);
        using var settle = new CancellationTokenSource(_settleTimeout, time);
        string outcome = failure is null
            ? await AcknowledgeAsync(delivery, "applied", settle.Token).ConfigureAwait(false)
            : await TrySettleFailureAsync(delivery, failure, settle.Token).ConfigureAwait(false);
        metrics.MessageHandled(outcome, time.GetElapsedTime(start));
        return outcome == Outage ? DeliveryResult.Outage : DeliveryResult.Settled;
    }

    private static async Task<string> AcknowledgeAsync(
        Delivery delivery, string outcome, CancellationToken cancellationToken)
    {
        await delivery.AcknowledgeAsync(cancellationToken).ConfigureAwait(false);
        return outcome;
    }

    /// <summary>One attempt with its own scope and timeout. Returns the failure, or null.</summary>
    private async Task<Exception?> TryApplyAsync(Delivery delivery)
    {
        try
        {
            var received = CloudEvent.Parse(delivery.Body.Span);
            using var activity = WorkerTelemetry.StartProcess(received);
            using var attempt = new CancellationTokenSource(AttemptTimeout, time);
            await using var scope = scopes.CreateAsyncScope();
            var requester = scope.ServiceProvider.GetRequiredService<ShipmentRequester>();
            bool applied = await requester.HandleAsync(received, attempt.Token).ConfigureAwait(false);
            LogHandled(received.Id, received.Type, received.TenantId, applied);
            return null;
        }
#pragma warning disable CA1031 // This is the boundary: every failure becomes a retry, a dead letter or an outage.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            return exception;
        }
    }

    /// <summary>
    /// Asks the store before it blames the message. The exception alone cannot
    /// tell: a timeout can come from this message or from a database that is gone.
    /// </summary>
    private async Task<string> TrySettleFailureAsync(
        Delivery delivery, Exception failure, CancellationToken cancellationToken)
    {
        await using var scope = scopes.CreateAsyncScope();
        var store = scope.ServiceProvider.GetRequiredService<IFailureStore>();
        try
        {
            if (await store.IsAvailableAsync(cancellationToken).ConfigureAwait(false))
            {
                return await SettleFailureAsync(delivery, failure, store, cancellationToken).ConfigureAwait(false);
            }

            LogOutage(failure);
        }
#pragma warning disable CA1031 // A result that is not stored is not a result. The message must come back.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            LogOutage(exception);
        }

        using var giveBack = new CancellationTokenSource(_settleTimeout, time);
        await delivery.ReturnAsync(TimeSpan.Zero, giveBack.Token).ConfigureAwait(false);
        return Outage;
    }

    private async Task<string> SettleFailureAsync(
        Delivery delivery, Exception failure, IFailureStore store, CancellationToken cancellationToken)
    {
        var reason = failure switch
        {
            InvalidEventException => DeadLetterClass.Invalid,
            RejectedEventException => DeadLetterClass.Permanent,
            _ => DeadLetterClass.Exhausted,
        };
        int attempts = await store.CountAttemptAsync(delivery.Body, cancellationToken).ConfigureAwait(false);
        if (reason == DeadLetterClass.Exhausted && retries.TryGetDelay(attempts, out var delay))
        {
            LogRetry(failure, attempts, delay.TotalSeconds);
            await delivery.ReturnAsync(delay, cancellationToken).ConfigureAwait(false);
            return "retried";
        }

        await store.AddDeadLetterAsync(
            new DeadLetter(reason, $"{failure.GetType().Name}: {failure.Message}", attempts, delivery.Body),
            cancellationToken).ConfigureAwait(false);
        LogDeadLettered(failure, DeadLetterClassNames.ToName(reason), attempts);
        return await AcknowledgeAsync(delivery, "dead_lettered", cancellationToken).ConfigureAwait(false);
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "event handled")]
    private partial void LogHandled(string eventId, string eventType, string tenant, bool applied);

    [LoggerMessage(Level = LogLevel.Warning, Message = "event failed and will be retried")]
    private partial void LogRetry(Exception exception, int attempts, double delaySeconds);

    [LoggerMessage(Level = LogLevel.Error, Message = "event dead-lettered")]
    private partial void LogDeadLettered(Exception exception, string deadLetterClass, int attempts);

    [LoggerMessage(Level = LogLevel.Error, Message = "store unavailable, event returned")]
    private partial void LogOutage(Exception exception);
}
