using System.Data.Common;

using Microsoft.EntityFrameworkCore.Diagnostics;

using Npgsql;

namespace Orders.IntegrationTests;

/// <summary>
/// Loses the connection at the first commit after <see cref="Arm"/>, before or
/// after PostgreSQL commits. Npgsql reports a transient error in both cases, so
/// EnableRetryOnFailure runs the unit of work again
/// (csharp/services/database.md, Transaction Rules).
/// </summary>
internal sealed class CommitFailure(bool afterCommit = false) : DbTransactionInterceptor
{
    private bool _armed;

    public CommitFailure Arm()
    {
        _armed = true;
        return this;
    }

    public override async ValueTask<InterceptionResult> TransactionCommittingAsync(
        DbTransaction transaction,
        TransactionEventData eventData,
        InterceptionResult result,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(transaction);
        if (!_armed)
        {
            return result;
        }

        _armed = false;
        await (afterCommit ? transaction.CommitAsync(cancellationToken) : transaction.RollbackAsync(cancellationToken));
        throw new NpgsqlException("connection lost during commit", new IOException("connection reset"));
    }
}
