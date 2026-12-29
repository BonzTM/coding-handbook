using System.Text;

using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Options;
using Microsoft.Extensions.Time.Testing;

using Orders.Core.Idempotency;
using Orders.Core.Identity;
using Orders.Infrastructure.Data;
using Orders.Infrastructure.Data.Idempotency;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>
/// The single transaction of an idempotent write (platform/http-contract.md,
/// Idempotent Writes), including the failures that only a real database shows.
/// </summary>
public sealed class PostgresIdempotencyRunnerTests(PostgresFixture postgres)
{
    private static readonly TimeSpan _ttl = TimeSpan.FromHours(24);

    private readonly CallerPrincipal _caller = new("user-1", PostgresFixture.NewTenant(), []);
    private readonly FakeTimeProvider _time = new(DateTimeOffset.UtcNow);

    private IdempotencyScope Scope => new(_caller, "orders.create", "key-1");

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Retry_ReplaysTheStoredResponse()
    {
        var first = Assert.IsType<IdempotencyResult.Executed>(await RunAsync());
        var retry = Assert.IsType<IdempotencyResult.Replayed>(await RunAsync());

        Assert.Equal(first.Response.Body.ToArray(), retry.Response.Body.ToArray());
        Assert.Equal(first.Response.Location, retry.Response.Location);
        Assert.Equal(1, await CountOrdersAsync());
    }

    [Fact]
    public async Task AnotherBody_IsAReusedKey()
    {
        await RunAsync();

        Assert.IsType<IdempotencyResult.KeyReused>(await RunAsync(fingerprint: "other"));
    }

    [Fact]
    public async Task Duplicate_DuringTheFirstRequest_IsInProgress_AndHasNoEffect()
    {
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var first = RunAsync(during: () =>
        {
            entered.SetResult();
            return release.Task;
        });
        await entered.Task.WaitAsync(Token);

        var duplicate = await RunAsync();
        release.SetResult();

        Assert.IsType<IdempotencyResult.InProgress>(duplicate);
        Assert.IsType<IdempotencyResult.Executed>(await first);
        Assert.Equal(1, await CountOrdersAsync());
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public async Task LostConnectionAtTheCommit_HasOneEffect(bool afterCommit)
    {
        var result = await RunAsync(new CommitFailure(afterCommit).Arm());

        Assert.IsType<IdempotencyResult.Executed>(result);
        Assert.Equal(1, await CountOrdersAsync());
        Assert.IsType<IdempotencyResult.Replayed>(await RunAsync());
    }

    [Fact]
    public async Task CancelledRequest_LeavesTheKeyFree()
    {
        using var cancellation = CancellationTokenSource.CreateLinkedTokenSource(Token);

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => RunAsync(
            during: () => cancellation.CancelAsync(), cancellationToken: cancellation.Token));

        Assert.Equal(0, await CountOrdersAsync());
        Assert.IsType<IdempotencyResult.Executed>(await RunAsync());
    }

    [Fact]
    public async Task FailedOperation_LeavesTheKeyFree()
    {
        await Assert.ThrowsAsync<InvalidOperationException>(() => RunAsync(
            during: () => throw new InvalidOperationException("domain rule")));

        Assert.Equal(0, await CountOrdersAsync());
        Assert.IsType<IdempotencyResult.Executed>(await RunAsync());
    }

    [Fact]
    public async Task ExpiredRecord_CountsAsAbsent()
    {
        await RunAsync();
        _time.Advance(_ttl);

        Assert.IsType<IdempotencyResult.Executed>(await RunAsync());
    }

    [Fact]
    public async Task Cleanup_DeletesOnlyExpiredRecords()
    {
        await RunAsync();
        _time.Advance(_ttl);
        await RunAsync(key: "key-2");
        await using var services = new ServiceCollection()
            .AddScoped(_ => postgres.CreateContext())
            .BuildServiceProvider();
        using var cleanup = new IdempotencyCleanupService(
            services.GetRequiredService<IServiceScopeFactory>(),
            _time,
            Settings,
            NullLogger<IdempotencyCleanupService>.Instance);

        await cleanup.DeleteExpiredAsync(Token);

        await using var db = postgres.CreateContext();
        Assert.Equal(
            ["key-2"],
            await db.IdempotencyRecords
                .Where(record => record.TenantId == _caller.Tenant.Value)
                .Select(record => record.Key)
                .ToArrayAsync(Token));
    }

    private static IOptions<IdempotencyOptions> Settings => Options.Create(new IdempotencyOptions { Ttl = _ttl });

    /// <summary>Stores one order, as the create endpoint does. <paramref name="during"/> runs before the commit.</summary>
    private async Task<IdempotencyResult> RunAsync(
        IInterceptor? interceptor = null,
        string fingerprint = "body",
        string key = "key-1",
        Func<Task>? during = null,
        CancellationToken? cancellationToken = null)
    {
        await using var db = postgres.CreateContext(interceptor is null ? [] : [interceptor]);
        var runner = new PostgresIdempotencyRunner(db, _time, Settings);
        return await runner.RunAsync(
            new IdempotencyScope(_caller, "orders.create", key),
            fingerprint,
            token => StoreOrderAsync(db, during, token),
            cancellationToken ?? Token);
    }

    private async Task<StoredResponse> StoreOrderAsync(
        OrdersDbContext db, Func<Task>? during, CancellationToken token)
    {
        var order = PostgresFixture.NewOrder(_caller.Tenant, $"ref-{Guid.NewGuid():N}");
        db.Orders.Add(order);
        await db.SaveChangesAsync(token);
        await (during?.Invoke() ?? Task.CompletedTask);
        return new StoredResponse(201, "application/json", Encoding.UTF8.GetBytes(order.Id.ToString()), $"/orders/{order.Id}");
    }

    private async Task<int> CountOrdersAsync()
    {
        await using var db = postgres.CreateContext();
        return await db.Orders.CountAsync(order => order.TenantId == _caller.Tenant, Token);
    }
}
