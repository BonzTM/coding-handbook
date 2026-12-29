using System.ComponentModel.DataAnnotations;

using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Options;

using Orders.Worker.Infrastructure.Data;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>How long the message tables keep their rows.</summary>
public sealed class RetentionOptions
{
    public const string SectionName = "Retention";

    /// <summary>Keep it above the retention of the stream. An event that is older can be applied twice.</summary>
    [Range(typeof(TimeSpan), "1.00:00:00", "365.00:00:00")]
    public TimeSpan Inbox { get; init; } = TimeSpan.FromDays(30);

    [Range(typeof(TimeSpan), "01:00:00", "365.00:00:00")]
    public TimeSpan SentOutbox { get; init; } = TimeSpan.FromDays(7);
}

/// <summary>Deletes old inbox rows, attempts and sent outbox rows. Waiting rows and dead letters stay.</summary>
internal sealed partial class RetentionService(
    IServiceScopeFactory scopes,
    TimeProvider time,
    IOptions<RetentionOptions> options,
    ILogger<RetentionService> logger) : BackgroundService
{
    private static readonly TimeSpan _interval = TimeSpan.FromHours(1);

    public async Task DeleteExpiredAsync(CancellationToken cancellationToken)
    {
        await using var scope = scopes.CreateAsyncScope();
        var db = scope.ServiceProvider.GetRequiredService<WorkerDbContext>();
        var now = time.GetUtcNow();
        var inboxCutoff = now - options.Value.Inbox;
        var outboxCutoff = now - options.Value.SentOutbox;
        await db.InboxMessages.Where(m => m.ProcessedAt <= inboxCutoff)
            .ExecuteDeleteAsync(cancellationToken).ConfigureAwait(false);
        await db.FailedAttempts.Where(a => a.UpdatedAt <= inboxCutoff)
            .ExecuteDeleteAsync(cancellationToken).ConfigureAwait(false);
        await db.OutboxMessages.Where(m => m.SentAt <= outboxCutoff)
            .ExecuteDeleteAsync(cancellationToken).ConfigureAwait(false);
    }

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        using var timer = new PeriodicTimer(_interval, time);
        while (await timer.WaitForNextTickAsync(stoppingToken).ConfigureAwait(false))
        {
            try
            {
                await DeleteExpiredAsync(stoppingToken).ConfigureAwait(false);
            }
#pragma warning disable CA1031 // The loop is the boundary. The next tick tries again.
            catch (Exception exception) when (exception is not OperationCanceledException)
#pragma warning restore CA1031
            {
                LogFailed(exception);
            }
        }
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "message retention failed")]
    private partial void LogFailed(Exception exception);
}
