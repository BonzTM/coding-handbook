using Microsoft.EntityFrameworkCore;

using Npgsql;

using Orders.Core.Orders;
using Orders.Infrastructure.Data.Repositories;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>
/// The provider reports a deadlock with the exception type of a stale version.
/// A client would then get a 409 for a server problem, and the retry would not
/// run (csharp/services/database.md, Concurrency).
/// </summary>
public sealed class DeadlockTests(PostgresFixture postgres)
{
    [Fact]
    public async Task Deadlock_IsRetried_AndIsNotAVersionConflict()
    {
        var token = TestContext.Current.CancellationToken;
        var (first, second) = await StoreTwoOrdersAsync(token);
        var (firstVersion, secondVersion) = (first.Version, second.Version);
        await using var rival = new RivalTransaction(postgres.ConnectionString);
        await rival.BeginAsync(second.Id, token);
        await using var db = postgres.CreateContext();
        var repository = new PostgresOrderRepository(db);
        int attempts = 0;
        var rivalLock = Task.CompletedTask;

        await db.Database.CreateExecutionStrategy().ExecuteAsync(async inner =>
        {
            attempts++;
            db.ChangeTracker.Clear();
            await using var transaction = await db.Database.BeginTransactionAsync(inner);
            await db.Database.ExecuteSqlAsync($"SET LOCAL deadlock_timeout = '50ms'", inner); // This side loses.
            await repository.UpdateAsync(first, firstVersion, inner);
            if (attempts == 1)
            {
                rivalLock = rival.LockAndCommitAsync(first.Id, inner);
                await rival.WaitUntilBlockedAsync(inner);
            }

            await repository.UpdateAsync(second, secondVersion, inner);
            await transaction.CommitAsync(inner);
        }, token);
        await rivalLock;

        Assert.Equal(2, attempts);
    }

    private async Task<(Order First, Order Second)> StoreTwoOrdersAsync(CancellationToken token)
    {
        var tenant = PostgresFixture.NewTenant();
        var orders = (PostgresFixture.NewOrder(tenant, "ref-1"), PostgresFixture.NewOrder(tenant, "ref-2"));
        await using var db = postgres.CreateContext();
        db.Orders.AddRange(orders.Item1, orders.Item2);
        await db.SaveChangesAsync(token);
        return orders;
    }

    /// <summary>Another writer that takes the same two row locks in the opposite order.</summary>
    private sealed class RivalTransaction(string connectionString) : IAsyncDisposable
    {
        private readonly NpgsqlConnection _connection = new(connectionString);

        public async Task BeginAsync(OrderId id, CancellationToken token)
        {
            await _connection.OpenAsync(token);
            await using var begin = new NpgsqlCommand("BEGIN; SET LOCAL deadlock_timeout = '1min'", _connection);
            await begin.ExecuteNonQueryAsync(token);
            await LockRowAsync(id, token);
        }

        public async Task LockAndCommitAsync(OrderId id, CancellationToken token)
        {
            await LockRowAsync(id, token);
            await using var commit = new NpgsqlCommand("COMMIT", _connection);
            await commit.ExecuteNonQueryAsync(token);
        }

        public async Task WaitUntilBlockedAsync(CancellationToken token)
        {
            await using var observer = new NpgsqlConnection(connectionString);
            await observer.OpenAsync(token);
            await using var command = new NpgsqlCommand("SELECT cardinality(pg_blocking_pids($1)) > 0", observer);
            command.Parameters.Add(new NpgsqlParameter { Value = _connection.ProcessID });
            while (!(bool)(await command.ExecuteScalarAsync(token))!)
            {
                await Task.Delay(TimeSpan.FromMilliseconds(5), token);
            }
        }

        public ValueTask DisposeAsync() => _connection.DisposeAsync();

        private async Task LockRowAsync(OrderId id, CancellationToken token)
        {
            await using var command = new NpgsqlCommand("SELECT 1 FROM orders WHERE id = $1 FOR UPDATE", _connection);
            command.Parameters.Add(new NpgsqlParameter { Value = id.Value });
            await command.ExecuteScalarAsync(token);
        }
    }
}
