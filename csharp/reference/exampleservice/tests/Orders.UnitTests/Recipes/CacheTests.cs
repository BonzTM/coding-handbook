using Microsoft.Extensions.Caching.Hybrid;
using Microsoft.Extensions.DependencyInjection;

using Orders.Core.Identity;
using Orders.Core.Orders;

using Xunit;

namespace Orders.UnitTests.Recipes;

/// <summary>The reader of csharp/services/caching.md: one load for many callers, and no data of another tenant.</summary>
public sealed class CacheTests
{
    [Fact]
    public async Task ParallelReads_LoadOnce_ForEachTenant()
    {
        var token = TestContext.Current.CancellationToken;
        var services = new ServiceCollection();
        services.AddHybridCache();
        await using var provider = services.BuildServiceProvider();
        var store = new CountingStore();
        var reader = new OrderSummaryReader(provider.GetRequiredService<HybridCache>(), store);
        var id = OrderId.New();

        var reads = Enumerable.Range(0, 20).Select(_ => reader.GetAsync(new TenantId("a"), id, token).AsTask()).ToArray();
        store.Release.SetResult();
        await Task.WhenAll(reads);
        var other = await reader.GetAsync(new TenantId("b"), id, token);

        Assert.Equal(2, store.Loads);
        Assert.Equal("b", other?.Reference);
    }

    private sealed class CountingStore : IOrderSummaryStore
    {
        private int _loads;

        public int Loads => _loads;

        public TaskCompletionSource Release { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public async Task<OrderSummary?> LoadAsync(TenantId tenant, OrderId id, CancellationToken cancellationToken)
        {
            Interlocked.Increment(ref _loads);
            await Release.Task.WaitAsync(cancellationToken);
            return new OrderSummary(tenant.Value);
        }
    }
}

public sealed record OrderSummary(string Reference);

public interface IOrderSummaryStore
{
    Task<OrderSummary?> LoadAsync(TenantId tenant, OrderId id, CancellationToken cancellationToken);
}

public sealed class OrderSummaryReader(HybridCache cache, IOrderSummaryStore store)
{
    private static readonly HybridCacheEntryOptions _options = new()
    {
        Expiration = TimeSpan.FromMinutes(5),
        LocalCacheExpiration = TimeSpan.FromMinutes(1),
    };

    public ValueTask<OrderSummary?> GetAsync(TenantId tenant, OrderId id, CancellationToken cancellationToken)
        => cache.GetOrCreateAsync(
            $"orders:summary:v1:{tenant.Value}:{id}",
            async token => await store.LoadAsync(tenant, id, token),
            _options,
            tags: [$"orders:summary:{tenant.Value}"],
            cancellationToken: cancellationToken);
}
