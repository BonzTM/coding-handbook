using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Messaging;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>Runs the relay until the shutdown. A full batch starts the next pass at once.</summary>
internal sealed partial class OutboxRelayService(
    IServiceScopeFactory scopes, RetryPolicy retries, TimeProvider time, ILogger<OutboxRelayService> logger) : BackgroundService
{
    private static readonly TimeSpan _pollInterval = TimeSpan.FromSeconds(1);
    private static readonly TimeSpan _passTimeout = TimeSpan.FromSeconds(10);

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        int failures = 0;
        while (!stoppingToken.IsCancellationRequested)
        {
            var result = await RunPassAsync().ConfigureAwait(false);
            failures = result.Failure is null || result.IsRowMoved ? 0 : failures + 1;
            if (failures > 0 || result.Sent < OutboxRelay.BatchSize)
            {
                // The rows wait safely, so the relay never gives up.
                var delay = failures == 0 ? _pollInterval : _pollInterval + retries.GetOutageDelay(failures - 1);
                await Task.Delay(delay, time, stoppingToken).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
            }
        }

        await RunPassAsync().ConfigureAwait(false); // the events of the last message
    }

    /// <summary>The timeout bounds the pass. The shutdown does not cancel it, so no row is sent twice for that reason.</summary>
    private async Task<RelayResult> RunPassAsync()
    {
        try
        {
            using var timeout = new CancellationTokenSource(_passTimeout, time);
            await using var scope = scopes.CreateAsyncScope();
            var relay = scope.ServiceProvider.GetRequiredService<OutboxRelay>();
            var result = await relay.PublishPendingAsync(timeout.Token).ConfigureAwait(false);
            if (result.IsRowMoved)
            {
                LogRowMoved(result.Failure);
            }
            else if (result.Failure is not null)
            {
                LogRelayFailed(result.Failure);
            }

            return result;
        }
#pragma warning disable CA1031 // The loop is the boundary. The rows stay pending for the next pass.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            LogRelayFailed(exception);
            return new RelayResult(0, exception);
        }
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "outbox relay failed")]
    private partial void LogRelayFailed(Exception exception);

    [LoggerMessage(Level = LogLevel.Error, Message = "outbox event dead-lettered")]
    private partial void LogRowMoved(Exception? exception);
}
