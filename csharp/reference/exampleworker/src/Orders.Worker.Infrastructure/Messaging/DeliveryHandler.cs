using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data.Configurations;
using Orders.Worker.Infrastructure.Telemetry;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// What happened to one delivery. In an outage the message went back, and
/// <see cref="Uncounted"/> names the attempt to take back when the store answers.
/// </summary>
internal sealed record DeliveryResult(string Outcome, CloudEvent? Uncounted = null)
{
    public const string Outage = "outage";

    public bool IsOutage => Outcome == Outage;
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
    AuditLogger audit,
    TimeProvider time,
    ILogger<DeliveryHandler> logger)
{
    public static readonly TimeSpan AttemptTimeout = TimeSpan.FromSeconds(10);

    /// <summary>For each call around the attempt. All of them together fit into the shutdown budget.</summary>
    private static readonly TimeSpan _storeTimeout = TimeSpan.FromSeconds(2);

    /// <summary>
    /// It takes no shutdown token. Its timeouts bound it inside the shutdown
    /// budget, so a stopping worker finishes the message that it holds.
    /// </summary>
    public async Task<DeliveryResult> HandleAsync(Delivery delivery)
    {
        ArgumentNullException.ThrowIfNull(delivery);
        long start = time.GetTimestamp();
        DeliveryResult result;
        try
        {
            result = await SettleAsync(delivery).ConfigureAwait(false);
        }
#pragma warning disable CA1031 // A result that is not stored is not a result. The message must come back.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            LogOutage(exception, eventId: null, eventType: null, eventSubject: null);
            result = new DeliveryResult(DeliveryResult.Outage);
        }

        if (result.IsOutage)
        {
            await TrySettleAsync(token => delivery.ReturnAsync(TimeSpan.Zero, token)).ConfigureAwait(false);
        }

        metrics.MessageHandled(result.Outcome, time.GetElapsedTime(start));
        return result;
    }

    private async Task<DeliveryResult> SettleAsync(Delivery delivery)
    {
        await using var scope = scopes.CreateAsyncScope();
        var store = scope.ServiceProvider.GetRequiredService<IDeliveryStore>();
        CloudEvent received;
        try
        {
            received = CloudEvent.Parse(delivery.Body.Span);
        }
        catch (InvalidEventException exception)
        {
            return await DeadLetterAsync(delivery, store, received: null, exception, attempt: 1).ConfigureAwait(false);
        }

        // It covers the settlement too, so that every record of the event has its trace.
        using var activity = WorkerTelemetry.StartProcess(received);
        int attempt = await WithTimeoutAsync(token => store.BeginAttemptAsync(received, token)).ConfigureAwait(false);
        if (attempt == 0)
        {
            return await AcknowledgeAsync(delivery, "duplicate").ConfigureAwait(false);
        }

        if (attempt > RetryPolicy.MaxAttempts)
        {
            // The last attempt began and never ended, so the process died in it.
            var cause = new InvalidOperationException("The process ended during the last attempt.");
            return await DeadLetterAsync(delivery, store, received, cause, attempt - 1).ConfigureAwait(false);
        }

        var failure = await TryApplyAsync(received, scope.ServiceProvider.GetRequiredService<ShipmentRequester>())
            .ConfigureAwait(false);
        return failure is null
            ? await AcknowledgeAsync(delivery, "applied").ConfigureAwait(false)
            : await SettleFailureAsync(delivery, received, store, failure, attempt).ConfigureAwait(false);
    }

    /// <summary>One attempt with its own timeout. Returns the failure, or null.</summary>
    private async Task<Exception?> TryApplyAsync(CloudEvent received, ShipmentRequester requester)
    {
        using var timeout = new CancellationTokenSource(AttemptTimeout, time);
        try
        {
            var shipment = await requester.HandleAsync(received, timeout.Token).ConfigureAwait(false);
            if (shipment is not null)
            {
                audit.Changed(received, "shipments.create", $"shipments/{shipment.Id}");
            }

            LogHandled(received.Id, received.Type, received.Subject, received.TenantId, shipment is not null);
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
    /// Asks the store before it blames the message. The exception alone cannot tell:
    /// a timeout can come from this message or from a database that is gone.
    /// </summary>
    private async Task<DeliveryResult> SettleFailureAsync(
        Delivery delivery, CloudEvent received, IDeliveryStore store, Exception failure, int attempt)
    {
        if (failure is InvalidEventException or RejectedEventException)
        {
            return await DeadLetterAsync(delivery, store, received, failure, attempt).ConfigureAwait(false);
        }

        if (!await IsAvailableAsync(store).ConfigureAwait(false))
        {
            LogOutage(failure, received.Id, received.Type, received.Subject);
            return new DeliveryResult(DeliveryResult.Outage, received);
        }

        if (!retries.TryGetDelay(attempt, out var delay))
        {
            return await DeadLetterAsync(delivery, store, received, failure, attempt).ConfigureAwait(false);
        }

        LogRetry(failure, received.Id, received.Type, received.Subject, attempt, delay.TotalSeconds);
        await TrySettleAsync(token => delivery.ReturnAsync(delay, token)).ConfigureAwait(false);
        return new DeliveryResult("retried");
    }

    private async Task<bool> IsAvailableAsync(IDeliveryStore store)
    {
        try
        {
            return await WithTimeoutAsync(store.IsAvailableAsync).ConfigureAwait(false);
        }
#pragma warning disable CA1031 // A check that fails is an answer.
        catch (Exception)
#pragma warning restore CA1031
        {
            return false;
        }
    }

    private async Task<DeliveryResult> DeadLetterAsync(
        Delivery delivery, IDeliveryStore store, CloudEvent? received, Exception failure, int attempt)
    {
        var reason = failure switch
        {
            InvalidEventException => DeadLetterClass.Invalid,
            RejectedEventException => DeadLetterClass.Permanent,
            _ => DeadLetterClass.Exhausted,
        };
        var letter = new DeadLetter(reason, $"{failure.GetType().Name}: {failure.Message}", attempt, delivery.Body);
        await WithTimeoutAsync(token => store.AddDeadLetterAsync(letter, token)).ConfigureAwait(false);
        LogDeadLettered(
            failure, received?.Id, received?.Type, received?.Subject, DeadLetterClassNames.ToName(reason), attempt);
        return await AcknowledgeAsync(delivery, "dead_lettered").ConfigureAwait(false);
    }

    private async Task<DeliveryResult> AcknowledgeAsync(Delivery delivery, string outcome)
    {
        await TrySettleAsync(delivery.AcknowledgeAsync).ConfigureAwait(false);
        return new DeliveryResult(outcome);
    }

    /// <summary>
    /// A failure here loses nothing: the result is durable, and the broker delivers
    /// the message again. A redelivery loop shows only in this count.
    /// </summary>
    private async Task TrySettleAsync(Func<CancellationToken, Task> settle)
    {
        try
        {
            await WithTimeoutAsync(settle).ConfigureAwait(false);
        }
#pragma warning disable CA1031 // It says nothing about the message or the store.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            metrics.SettlementFailed();
            LogNotSettled(exception);
        }
    }

    private async Task WithTimeoutAsync(Func<CancellationToken, Task> action)
    {
        using var timeout = new CancellationTokenSource(_storeTimeout, time);
        await action(timeout.Token).ConfigureAwait(false);
    }

    private async Task<T> WithTimeoutAsync<T>(Func<CancellationToken, Task<T>> action)
    {
        using var timeout = new CancellationTokenSource(_storeTimeout, time);
        return await action(timeout.Token).ConfigureAwait(false);
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "event handled")]
    private partial void LogHandled(
        string eventId, string eventType, string eventSubject, string tenant, bool applied);

    [LoggerMessage(Level = LogLevel.Warning, Message = "event failed and will be retried")]
    private partial void LogRetry(
        Exception exception, string eventId, string eventType, string eventSubject, int attempt, double delaySeconds);

    [LoggerMessage(Level = LogLevel.Error, Message = "event dead-lettered")]
    private partial void LogDeadLettered(
        Exception exception,
        string? eventId,
        string? eventType,
        string? eventSubject,
        string deadLetterClass,
        int attempt);

    [LoggerMessage(Level = LogLevel.Warning, Message = "event not settled")]
    private partial void LogNotSettled(Exception exception);

    [LoggerMessage(Level = LogLevel.Error, Message = "store unavailable, event returned")]
    private partial void LogOutage(
        Exception exception, string? eventId, string? eventType, string? eventSubject);
}
