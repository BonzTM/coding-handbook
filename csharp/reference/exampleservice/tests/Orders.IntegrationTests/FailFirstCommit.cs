using System.Data.Common;

using Microsoft.EntityFrameworkCore.Diagnostics;

using Npgsql;

namespace Orders.IntegrationTests;

/// <summary>
/// Loses the connection during the first commit after <see cref="Arm"/>. The
/// transaction rolls back and Npgsql reports a transient error, so
/// EnableRetryOnFailure runs the unit of work again. This is the case that
/// separates a safe retry from a silent data loss
/// (csharp/services/database.md, Transaction Rules).
/// </summary>
internal sealed class FailFirstCommit : DbTransactionInterceptor
{
    private bool _armed;

    public void Arm() => _armed = true;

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
        await transaction.RollbackAsync(cancellationToken);
        throw new NpgsqlException("connection lost during commit", new IOException("connection reset"));
    }
}
