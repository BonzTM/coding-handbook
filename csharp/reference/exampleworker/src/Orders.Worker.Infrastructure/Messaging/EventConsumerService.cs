using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// Reads one message at a time. The stopping token ends the wait for the next
/// message and never the message in progress. After a broker failure the loop
/// starts again, because a worker that stops reading looks healthy.
/// </summary>
internal sealed partial class EventConsumerService(
    IMessageSource source,
    DeliveryHandler handler,
    IServiceScopeFactory scopes,
    RetryPolicy retries,
    OutageState outage,
    TimeProvider time,
    ILogger<EventConsumerService> logger) : BackgroundService
{
    private static readonly TimeSpan _restartDelay = TimeSpan.FromSeconds(5);
    private static readonly TimeSpan _checkTimeout = TimeSpan.FromSeconds(5);

    /// <summary>Checks since the last settled message, so that a store that only looks healthy cannot cause a busy loop.</summary>
    private int _checks;

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (!stoppingToken.IsCancellationRequested)
        {
            try
            {
                await ReadAsync(stoppingToken).ConfigureAwait(false);
            }
            catch (OperationCanceledException) when (stoppingToken.IsCancellationRequested)
            {
                return;
            }
#pragma warning disable CA1031 // The loop is the boundary. The broker delivers an unsettled message again.
            catch (Exception exception)
#pragma warning restore CA1031
            {
                LogReadFailed(exception);
                await Task.Delay(_restartDelay, time, stoppingToken).ConfigureAwait(false);
            }
        }
    }

    /// <summary>The source fetches only when this loop asks, so a wait for recovery also stops the fetching.</summary>
    private async Task ReadAsync(CancellationToken stoppingToken)
    {
        await foreach (var delivery in source.ReadAllAsync(stoppingToken).ConfigureAwait(false))
        {
            var result = await handler.HandleAsync(delivery).ConfigureAwait(false);
            if (!result.IsOutage)
            {
                _checks = 0;
                continue;
            }

            outage.IsActive = true;
            await WaitForStoreAsync(result.Uncounted, stoppingToken).ConfigureAwait(false);
            outage.IsActive = false;
            LogRecovered();
        }
    }

    /// <summary>
    /// Waits without a limit. Only an operator can end an outage, and no message may
    /// pay for it. The count goes back first, before another delivery can use it.
    /// </summary>
    private async Task WaitForStoreAsync(CloudEvent? uncounted, CancellationToken stoppingToken)
    {
        do
        {
            await Task.Delay(retries.GetOutageDelay(_checks++), time, stoppingToken).ConfigureAwait(false);
        }
        while (!await TryRecoverAsync(uncounted).ConfigureAwait(false));
    }

    private async Task<bool> TryRecoverAsync(CloudEvent? uncounted)
    {
        try
        {
            using var timeout = new CancellationTokenSource(_checkTimeout, time);
            await using var scope = scopes.CreateAsyncScope();
            var store = scope.ServiceProvider.GetRequiredService<IDeliveryStore>();
            if (!await store.IsAvailableAsync(timeout.Token).ConfigureAwait(false))
            {
                return false;
            }

            if (uncounted is not null)
            {
                await store.TakeBackAttemptAsync(uncounted, timeout.Token).ConfigureAwait(false);
            }

            return true;
        }
#pragma warning disable CA1031 // A check that fails is an answer.
        catch (Exception)
#pragma warning restore CA1031
        {
            return false;
        }
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "reading from the broker failed")]
    private partial void LogReadFailed(Exception exception);

    [LoggerMessage(Level = LogLevel.Information, Message = "store available, reading continues")]
    private partial void LogRecovered();
}
