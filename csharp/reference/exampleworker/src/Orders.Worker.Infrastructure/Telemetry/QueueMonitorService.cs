using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Telemetry;

/// <summary>Measures what waits. A gauge callback cannot do it, because it must not block on a database.</summary>
internal sealed partial class QueueMonitorService(
    IServiceScopeFactory scopes,
    IMessageSource source,
    WorkerMetrics metrics,
    TimeProvider time,
    ILogger<QueueMonitorService> logger) : BackgroundService
{
    private static readonly TimeSpan _interval = TimeSpan.FromSeconds(15);

    public async Task<QueueSnapshot> MeasureAsync(CancellationToken cancellationToken)
    {
        await using var scope = scopes.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<WorkerDbContext>();
        var waiting = db.OutboxMessages.Where(m => m.SentAt == null);
        long outbox = await waiting.LongCountAsync(cancellationToken).ConfigureAwait(false);
        var oldest = await waiting.OrderBy(m => m.Sequence).Select(m => (DateTimeOffset?)m.CreatedAt)
            .FirstOrDefaultAsync(cancellationToken).ConfigureAwait(false);
        long deadLetters = await db.DeadLetters.LongCountAsync(d => d.RedrivenAt == null, cancellationToken)
            .ConfigureAwait(false);
        long pending = await source.CountPendingAsync(cancellationToken).ConfigureAwait(false);
        return new QueueSnapshot(
            pending, outbox, oldest is null ? TimeSpan.Zero : time.GetUtcNow() - oldest.Value, deadLetters);
    }

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        using var timer = new PeriodicTimer(_interval, time);
        while (await timer.WaitForNextTickAsync(stoppingToken).ConfigureAwait(false))
        {
            try
            {
                metrics.QueuesObserved(await MeasureAsync(stoppingToken).ConfigureAwait(false));
            }
#pragma warning disable CA1031 // The loop is the boundary. The next tick measures again.
            catch (Exception exception) when (exception is not OperationCanceledException)
#pragma warning restore CA1031
            {
                LogFailed(exception);
            }
        }
    }

    [LoggerMessage(Level = LogLevel.Warning, Message = "queue measurement failed")]
    private partial void LogFailed(Exception exception);
}
