using System.Security.Cryptography;

using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data.Configurations;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>The attempts, in the inbox row of each event, and the dead letters.</summary>
internal sealed class DeliveryStore(WorkerDbContext db, TimeProvider time) : IDeliveryStore
{
    public Task<bool> IsAvailableAsync(CancellationToken cancellationToken)
        => db.Database.CanConnectAsync(cancellationToken);

    public Task<int> BeginAttemptAsync(CloudEvent received, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(received);
        return db.Database
            .SqlQuery<int>(
                $"""
                INSERT INTO inbox_messages (source, event_id, attempts, received_at)
                VALUES ({received.Source}, {received.Id}, 1, {time.GetUtcNow()})
                ON CONFLICT (source, event_id) DO UPDATE SET attempts = inbox_messages.attempts + 1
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
            .Where(m => m.Source == received.Source && m.EventId == received.Id && m.Attempts > 0)
            .ExecuteUpdateAsync(row => row.SetProperty(m => m.Attempts, m => m.Attempts - 1), cancellationToken);
    }

    /// <summary>
    /// The key is the hash of the body, because an invalid message has no usable ID.
    /// The acknowledgement can fail after the first write, so a second write of the
    /// same message changes the row and adds none. It also opens a letter again
    /// that a redrive could not repair.
    /// </summary>
    public Task AddDeadLetterAsync(DeadLetter letter, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(letter);
        string fingerprint = Convert.ToHexStringLower(SHA256.HashData(letter.Body.Span));
        string name = DeadLetterClassNames.ToName(letter.Class);
        string reason = letter.Reason.Length <= DeadLetterRecordConfiguration.MaxReasonLength
            ? letter.Reason
            : letter.Reason[..DeadLetterRecordConfiguration.MaxReasonLength];
        return db.Database.ExecuteSqlAsync(
            $"""
            INSERT INTO dead_letters (fingerprint, class, reason, attempts, body, created_at)
            VALUES ({fingerprint}, {name}, {reason}, {letter.Attempts}, {letter.Body.ToArray()}, {time.GetUtcNow()})
            ON CONFLICT (fingerprint) DO UPDATE
            SET class = excluded.class, reason = excluded.reason, attempts = excluded.attempts, redriven_at = NULL
            """,
            cancellationToken);
    }
}
