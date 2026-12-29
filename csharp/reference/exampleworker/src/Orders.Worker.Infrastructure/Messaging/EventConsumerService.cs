using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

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
            if (await handler.HandleAsync(delivery).ConfigureAwait(false) == DeliveryResult.Settled)
            {
                _checks = 0;
                continue;
            }

            outage.IsActive = true;
            await WaitForStoreAsync(stoppingToken).ConfigureAwait(false);
            outage.IsActive = false;
            LogRecovered();
        }
    }

    /// <summary>Waits without a limit. Only an operator can end an outage, and no message may pay for it.</summary>
    private async Task WaitForStoreAsync(CancellationToken stoppingToken)
    {
        do
        {
            await Task.Delay(retries.GetOutageDelay(_checks++), time, stoppingToken).ConfigureAwait(false);
        }
        while (!await IsStoreAvailableAsync().ConfigureAwait(false));
    }

    private async Task<bool> IsStoreAvailableAsync()
    {
        try
        {
            using var timeout = new CancellationTokenSource(_checkTimeout, time);
            await using var scope = scopes.CreateAsyncScope();
            return await scope.ServiceProvider.GetRequiredService<IFailureStore>()
                .IsAvailableAsync(timeout.Token).ConfigureAwait(false);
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
