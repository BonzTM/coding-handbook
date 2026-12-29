using System.Security.Cryptography;

using Microsoft.EntityFrameworkCore;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Infrastructure.Data.Configurations;

namespace Orders.Worker.Infrastructure.Data;

internal static class DeadLetterCommands
{
    /// <summary>
    /// The key is the hash of the body, because an invalid message has no usable ID.
    /// The acknowledgement can fail after the first write, so a second write of the
    /// same message changes the row and adds none. It also opens a letter again
    /// that a redrive could not repair.
    /// </summary>
    public static Task AddDeadLetterAsync(
        this WorkerDbContext db, string queue, DeadLetter letter, DateTimeOffset now, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(letter);
        string fingerprint = Convert.ToHexStringLower(SHA256.HashData(letter.Body.Span));
        string name = DeadLetterClassNames.ToName(letter.Class);
        string reason = letter.Reason.Length <= DeadLetterRecordConfiguration.MaxReasonLength
            ? letter.Reason
            : letter.Reason[..DeadLetterRecordConfiguration.MaxReasonLength];
        return db.Database.ExecuteSqlAsync(
            $"""
            INSERT INTO dead_letters (queue, fingerprint, class, reason, attempts, body, created_at)
            VALUES ({queue}, {fingerprint}, {name}, {reason}, {letter.Attempts}, {letter.Body.ToArray()}, {now})
            ON CONFLICT (queue, fingerprint) DO UPDATE
            SET class = excluded.class, reason = excluded.reason, attempts = excluded.attempts, redriven_at = NULL
            """,
            cancellationToken);
    }
}
