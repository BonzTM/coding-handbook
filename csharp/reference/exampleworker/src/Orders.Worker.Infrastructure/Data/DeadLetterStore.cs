using System.Security.Cryptography;

using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data.Configurations;

namespace Orders.Worker.Infrastructure.Data;

/// <summary>
/// Dead letters in PostgreSQL. A second write of the same message changes
/// nothing, because the acknowledgement can fail after the first one.
/// </summary>
internal sealed class DeadLetterStore(WorkerDbContext db, TimeProvider time) : IDeadLetterStore
{
    public Task AddAsync(DeadLetter letter, CancellationToken cancellationToken)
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
