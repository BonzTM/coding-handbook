using Microsoft.EntityFrameworkCore;

using Orders.Core.Identity;
using Orders.Core.Orders;
using Orders.Infrastructure.Data;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>
/// The two transaction patterns of csharp/services/database.md (Transaction
/// Rules) when the first commit fails. Two orders stand for any two rows that
/// must commit together, for example an entity and its outbox message.
/// </summary>
public sealed class CommitRetryTests(PostgresFixture postgres)
{
    private readonly TenantId _tenant = PostgresFixture.NewTenant();

    [Fact]
    public async Task OneSaveChanges_WhenFirstCommitFails_StoresBothRows()
    {
        var cancellationToken = TestContext.Current.CancellationToken;
        var commits = new CommitFailure();
        await using OrdersDbContext db = postgres.CreateContext(commits);
        db.Orders.AddRange(NewOrder("first"), NewOrder("second"));
        commits.Arm();

        await db.SaveChangesAsync(cancellationToken);

        Assert.Equal(2, await CountAsync(cancellationToken));
    }

    [Fact]
    public async Task ExplicitTransaction_WhenFirstCommitFails_StoresBothRows()
    {
        var cancellationToken = TestContext.Current.CancellationToken;
        var commits = new CommitFailure();
        await using OrdersDbContext db = postgres.CreateContext(commits);
        var order = NewOrder("first");
        db.Orders.AddRange(order, NewOrder("second"));
        commits.Arm();

        await db.Database.CreateExecutionStrategy().ExecuteInTransactionAsync(
            db,
            operation: (context, token) => context.SaveChangesAsync(acceptAllChangesOnSuccess: false, token),
            verifySucceeded: (context, token) => context.Orders.AsNoTracking().AnyAsync(o => o.Id == order.Id, token),
            cancellationToken);
        db.ChangeTracker.AcceptAllChanges();

        Assert.Equal(2, await CountAsync(cancellationToken));
    }

    private Order NewOrder(string reference) => PostgresFixture.NewOrder(_tenant, reference);

    private async Task<int> CountAsync(CancellationToken cancellationToken)
    {
        await using OrdersDbContext reader = postgres.CreateContext();
        return await reader.Orders.CountAsync(o => o.TenantId == _tenant, cancellationToken);
    }
}
