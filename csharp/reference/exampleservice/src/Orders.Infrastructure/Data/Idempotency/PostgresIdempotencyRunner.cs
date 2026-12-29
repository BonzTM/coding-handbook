using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Options;

using Orders.Core.Idempotency;

namespace Orders.Infrastructure.Data.Idempotency;

/// <summary>
/// The claim, the write and the stored response in one transaction
/// (platform/http-contract.md, Idempotent Writes).
///
/// The claim is a transaction-scoped advisory lock. PostgreSQL releases it with
/// the transaction, so a crash leaves nothing behind and no recovery job is
/// necessary. A duplicate that arrives during the first request gets false from
/// the lock at once; without the lock, its INSERT would wait for the first
/// transaction.
///
/// The repository uses the same scoped context, so its write joins this
/// transaction.
/// </summary>
public sealed class PostgresIdempotencyRunner(
    OrdersDbContext db,
    TimeProvider time,
    IOptions<IdempotencyOptions> options) : IIdempotencyRunner
{
    public Task<IdempotencyResult> RunAsync(
        IdempotencyScope scope,
        string fingerprint,
        Func<CancellationToken, Task<StoredResponse>> operation,
        CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(scope);
        ArgumentException.ThrowIfNullOrEmpty(fingerprint);
        ArgumentNullException.ThrowIfNull(operation);

        StoredResponse? produced = null;
        return db.Database.CreateExecutionStrategy().ExecuteAsync(
            async token =>
            {
                var result = await AttemptAsync(
                    scope,
                    fingerprint,
                    async inner => produced = await operation(inner).ConfigureAwait(false),
                    token).ConfigureAwait(false);
                return IsOwnCommit(result, produced) ? new IdempotencyResult.Executed(produced!) : result;
            },
            cancellationToken);
    }

    /// <summary>
    /// True when a commit succeeded but its answer was lost. The next attempt then
    /// finds the record of this call, and the caller must not see a replay.
    /// </summary>
    private static bool IsOwnCommit(IdempotencyResult result, StoredResponse? produced)
        => result is IdempotencyResult.Replayed replayed
            && produced is not null
            && replayed.Response.Body.Span.SequenceEqual(produced.Body.Span);

    /// <summary>
    /// One attempt. A transient failure runs it again, so it starts with an empty
    /// change tracker and builds all its state itself.
    /// </summary>
    private async Task<IdempotencyResult> AttemptAsync(
        IdempotencyScope scope,
        string fingerprint,
        Func<CancellationToken, Task<StoredResponse>> operation,
        CancellationToken cancellationToken)
    {
        db.ChangeTracker.Clear();
        await using var transaction = await db.Database.BeginTransactionAsync(cancellationToken).ConfigureAwait(false);
        if (!await TryLockAsync(scope, cancellationToken).ConfigureAwait(false))
        {
            return new IdempotencyResult.InProgress();
        }

        var existing = await FindCurrentAsync(scope, cancellationToken).ConfigureAwait(false);
        if (existing is not null)
        {
            return Classify(existing, fingerprint);
        }

        var response = await operation(cancellationToken).ConfigureAwait(false);
        db.IdempotencyRecords.Add(NewRecord(scope, fingerprint, response));
        await db.SaveChangesAsync(cancellationToken).ConfigureAwait(false);
        await transaction.CommitAsync(cancellationToken).ConfigureAwait(false);
        return new IdempotencyResult.Executed(response);
    }

    private Task<bool> TryLockAsync(IdempotencyScope scope, CancellationToken cancellationToken)
    {
        // The parts cannot contain a line feed, so two scopes never share a name.
        // A hash collision only delays an unrelated request: it gets one 409.
        string name = string.Join('\n', scope.TenantId.Value, scope.Subject, scope.Operation, scope.Key);
        return db.Database
            .SqlQuery<bool>($"""SELECT pg_try_advisory_xact_lock(hashtextextended({name}, 0)) AS "Value" """)
            .SingleAsync(cancellationToken);
    }

    /// <summary>The stored record, or null. An expired record is deleted and counts as absent.</summary>
    private async Task<IdempotencyRecord?> FindCurrentAsync(
        IdempotencyScope scope, CancellationToken cancellationToken)
    {
        var matches = db.IdempotencyRecords.Where(r =>
            r.TenantId == scope.TenantId.Value
            && r.Subject == scope.Subject
            && r.Operation == scope.Operation
            && r.Key == scope.Key);
        var record = await matches.SingleOrDefaultAsync(cancellationToken).ConfigureAwait(false);
        if (record is null || record.CreatedAt + options.Value.Ttl > time.GetUtcNow())
        {
            return record;
        }

        await matches.ExecuteDeleteAsync(cancellationToken).ConfigureAwait(false);
        return null;
    }

    private static IdempotencyResult Classify(IdempotencyRecord record, string fingerprint)
        => string.Equals(record.Fingerprint, fingerprint, StringComparison.Ordinal)
            ? new IdempotencyResult.Replayed(
                new StoredResponse(record.StatusCode, record.ContentType, record.Body, record.Location))
            : new IdempotencyResult.KeyReused();

    private IdempotencyRecord NewRecord(IdempotencyScope scope, string fingerprint, StoredResponse response) => new()
    {
        TenantId = scope.TenantId.Value,
        Subject = scope.Subject,
        Operation = scope.Operation,
        Key = scope.Key,
        Fingerprint = fingerprint,
        StatusCode = response.StatusCode,
        ContentType = response.ContentType,
        Body = response.Body.ToArray(),
        Location = response.Location,
        CreatedAt = time.GetUtcNow(),
    };
}
