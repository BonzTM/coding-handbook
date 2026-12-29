using System.Security.Cryptography;

using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data.Configurations;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// Failed attempts and dead letters in PostgreSQL. Both use the hash of the body
/// as the key, because an invalid message has no usable ID.
/// </summary>
internal sealed class FailureStore(WorkerDbContext db, TimeProvider time) : IFailureStore
{
    public Task<bool> IsAvailableAsync(CancellationToken cancellationToken)
        => db.Database.CanConnectAsync(cancellationToken);

    public Task<int> CountAttemptAsync(ReadOnlyMemory<byte> body, CancellationToken cancellationToken)
        => db.Database
            .SqlQuery<int>(
                $"""
                INSERT INTO failed_attempts (fingerprint, attempts, updated_at)
                VALUES ({Fingerprint(body)}, 1, {time.GetUtcNow()})
                ON CONFLICT (fingerprint) DO UPDATE
                SET attempts = failed_attempts.attempts + 1, updated_at = excluded.updated_at
                RETURNING attempts AS "Value"
                """)
            .AsAsyncEnumerable()
            .SingleAsync(cancellationToken)
            .AsTask();

    /// <summary>
    /// The acknowledgement can fail after the first write, so a second write of the
    /// same message changes the row and adds none. It also opens a letter again
    /// that a redrive could not repair.
    /// </summary>
    public Task AddDeadLetterAsync(DeadLetter letter, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(letter);
        string fingerprint = Fingerprint(letter.Body);
        string name = DeadLetterClassNames.ToName(letter.Class);
        string reason = letter.Reason.Length <= DeadLetterRecordConfiguration.MaxReasonLength
            ? letter.Reason
            : letter.Reason[..DeadLetterRecordConfiguration.MaxReasonLength];
        return db.Database.ExecuteSqlAsync(
            $"""
            WITH counted AS (DELETE FROM failed_attempts WHERE fingerprint = {fingerprint})
            INSERT INTO dead_letters (fingerprint, class, reason, attempts, body, created_at)
            VALUES ({fingerprint}, {name}, {reason}, {letter.Attempts}, {letter.Body.ToArray()}, {time.GetUtcNow()})
            ON CONFLICT (fingerprint) DO UPDATE
            SET class = excluded.class, reason = excluded.reason, attempts = excluded.attempts, redriven_at = NULL
            """,
            cancellationToken);
    }

    private static string Fingerprint(ReadOnlyMemory<byte> body) => Convert.ToHexStringLower(SHA256.HashData(body.Span));
}
