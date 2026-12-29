using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data.Configurations;
using Orders.Worker.Infrastructure.Telemetry;

namespace Orders.Worker.Infrastructure.Messaging;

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

    private static readonly TimeSpan _settleTimeout = TimeSpan.FromSeconds(5);

    /// <summary>
    /// It takes no shutdown token. The two timeouts bound it inside the shutdown
    /// budget, so a stopping worker finishes the message that it holds.
    /// </summary>
    public async Task HandleAsync(Delivery delivery)
    {
        ArgumentNullException.ThrowIfNull(delivery);
        long start = time.GetTimestamp();
        var failure = await TryApplyAsync(delivery).ConfigureAwait(false);
        using var settle = new CancellationTokenSource(_settleTimeout, time);
        string outcome = failure is null
            ? await AcknowledgeAsync(delivery, settle.Token).ConfigureAwait(false)
            : await SettleFailureAsync(delivery, failure, settle.Token).ConfigureAwait(false);
        metrics.MessageHandled(outcome, time.GetElapsedTime(start));
    }

    private static DeadLetterClass Classify(Exception failure) => failure switch
    {
        InvalidEventException => DeadLetterClass.Invalid,
        RejectedEventException => DeadLetterClass.Permanent,
        _ => DeadLetterClass.Exhausted,
    };

    private static async Task<string> AcknowledgeAsync(Delivery delivery, CancellationToken cancellationToken)
    {
        await delivery.AcknowledgeAsync(cancellationToken).ConfigureAwait(false);
        return "applied";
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
            LogHandled(received.Id, received.Type, received.TenantId, applied, delivery.Attempt);
            return null;
        }
#pragma warning disable CA1031 // This is the boundary: every failure becomes a retry or a dead letter.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            return exception;
        }
    }

    private async Task<string> SettleFailureAsync(
        Delivery delivery, Exception failure, CancellationToken cancellationToken)
    {
        var reason = Classify(failure);
        if (reason == DeadLetterClass.Exhausted && retries.TryGetDelay(delivery.Attempt, out var delay))
        {
            LogRetry(failure, delivery.Attempt, delay.TotalSeconds);
            await delivery.RetryAsync(delay, cancellationToken).ConfigureAwait(false);
            return "retried";
        }

        try
        {
            await using var scope = scopes.CreateAsyncScope();
            await scope.ServiceProvider.GetRequiredService<IDeadLetterStore>().AddAsync(
                new DeadLetter(reason, $"{failure.GetType().Name}: {failure.Message}", delivery.Attempt, delivery.Body),
                cancellationToken).ConfigureAwait(false);
        }
#pragma warning disable CA1031 // Without a stored dead letter the message must come back.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            LogDeadLetterFailed(exception);
            await delivery.RetryAsync(RetryPolicy.LongestDelay, CancellationToken.None).ConfigureAwait(false);
            return "dead_letter_failed";
        }

        LogDeadLettered(failure, DeadLetterClassNames.ToName(reason), delivery.Attempt);
        await delivery.AcknowledgeAsync(cancellationToken).ConfigureAwait(false);
        return "dead_lettered";
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "event handled")]
    private partial void LogHandled(string eventId, string eventType, string tenant, bool applied, int attempt);

    [LoggerMessage(Level = LogLevel.Warning, Message = "event failed and will be retried")]
    private partial void LogRetry(Exception exception, int attempt, double delaySeconds);

    [LoggerMessage(Level = LogLevel.Error, Message = "event dead-lettered")]
    private partial void LogDeadLettered(Exception exception, string deadLetterClass, int attempt);

    [LoggerMessage(Level = LogLevel.Error, Message = "dead letter not stored")]
    private partial void LogDeadLetterFailed(Exception exception);
}
