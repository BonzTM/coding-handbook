using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>Runs the relay until the shutdown. A full batch starts the next pass at once.</summary>
internal sealed partial class OutboxRelayService(
    IServiceScopeFactory scopes, TimeProvider time, ILogger<OutboxRelayService> logger) : BackgroundService
{
    private static readonly TimeSpan _pollInterval = TimeSpan.FromSeconds(1);
    private static readonly TimeSpan _passTimeout = TimeSpan.FromSeconds(10);

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (!stoppingToken.IsCancellationRequested)
        {
            int sent = await RunPassAsync().ConfigureAwait(false);
            if (sent < OutboxRelay.BatchSize)
            {
                await Task.Delay(_pollInterval, time, stoppingToken).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
            }
        }

        await RunPassAsync().ConfigureAwait(false); // the events of the last message
    }

    /// <summary>The timeout bounds the pass. The shutdown does not cancel it, so no row is sent twice for that reason.</summary>
    private async Task<int> RunPassAsync()
    {
        try
        {
            using var timeout = new CancellationTokenSource(_passTimeout, time);
            await using var scope = scopes.CreateAsyncScope();
            var relay = scope.ServiceProvider.GetRequiredService<OutboxRelay>();
            var result = await relay.PublishPendingAsync(timeout.Token).ConfigureAwait(false);
            if (result.Failure is not null)
            {
                LogRelayFailed(result.Failure);
            }

            return result.Sent;
        }
#pragma warning disable CA1031 // The loop is the boundary. The rows stay pending for the next pass.
        catch (Exception exception)
#pragma warning restore CA1031
        {
            LogRelayFailed(exception);
            return 0;
        }
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "outbox relay failed")]
    private partial void LogRelayFailed(Exception exception);
}
