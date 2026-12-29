using System.Data;
using System.Data.Common;

using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Infrastructure;

namespace Orders.Worker.Infrastructure.Data;

internal static class DatabasePing
{
    /// <summary>
    /// One query on a connection of the pool. <c>CanConnectAsync</c> opens a new
    /// connection each time, and EF Core retries it, so it needs up to a minute to
    /// say no. This method does not go through EF Core.
    /// </summary>
    public static async Task<bool> AnswersAsync(this DatabaseFacade database, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(database);
        var connection = database.GetDbConnection();
        bool isOwner = connection.State == ConnectionState.Closed;
        try
        {
            if (isOwner)
            {
                await connection.OpenAsync(cancellationToken).ConfigureAwait(false);
            }

            await using var command = connection.CreateCommand();
            command.CommandText = "SELECT 1";
            await command.ExecuteScalarAsync(cancellationToken).ConfigureAwait(false);
            return true;
        }
        catch (DbException)
        {
            return false;
        }
        finally
        {
            if (isOwner)
            {
                await connection.CloseAsync().ConfigureAwait(false);
            }
        }
    }
}
