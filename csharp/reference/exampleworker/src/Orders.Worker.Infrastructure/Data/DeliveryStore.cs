using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>The attempts, in the inbox row of each event, and the dead letters.</summary>
internal sealed class DeliveryStore(
    WorkerDbContext db, DatabasePing database, ConsumerName consumer, TimeProvider time) : IDeliveryStore
{
    public Task<bool> IsAvailableAsync(CancellationToken cancellationToken)
        => database.AnswersAsync(cancellationToken);

    public Task<int> BeginAttemptAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(received);
        return db.Database
            .SqlQuery<int>(
                $"""
                INSERT INTO inbox_messages (consumer, source, event_id, attempts, received_at)
                VALUES ({consumer.Value}, {received.Source}, {received.Id}, 1, {time.GetUtcNow()})
                ON CONFLICT (consumer, source, event_id) DO UPDATE SET attempts = inbox_messages.attempts + 1
                RETURNING CASE WHEN processed_at IS NULL THEN attempts ELSE 0 END AS "Value"
                """)
            .AsAsyncEnumerable()
            .SingleAsync(cancellationToken)
            .AsTask();
    }

    public Task TakeBackAttemptAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(received);
        return db.InboxMessages
            .Where(m => m.Consumer == consumer.Value && m.Source == received.Source && m.EventId == received.Id)
            .Where(m => m.Attempts > 0)
            .ExecuteUpdateAsync(row => row.SetProperty(m => m.Attempts, m => m.Attempts - 1), cancellationToken);
    }

    public Task AddDeadLetterAsync(DeadLetter letter, CancellationToken cancellationToken)
        => db.AddDeadLetterAsync(consumer.Value, letter, time.GetUtcNow(), cancellationToken);
}
