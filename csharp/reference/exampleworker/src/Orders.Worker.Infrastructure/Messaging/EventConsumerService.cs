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
    TimeProvider time,
    ILogger<EventConsumerService> logger) : BackgroundService
{
    private static readonly TimeSpan _restartDelay = TimeSpan.FromSeconds(5);

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (!stoppingToken.IsCancellationRequested)
        {
            try
            {
                await foreach (var delivery in source.ReadAllAsync(stoppingToken).ConfigureAwait(false))
                {
                    await handler.HandleAsync(delivery).ConfigureAwait(false);
                }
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

    [LoggerMessage(Level = LogLevel.Error, Message = "reading from the broker failed")]
    private partial void LogReadFailed(Exception exception);
}
