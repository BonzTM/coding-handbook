# Caching

When a cache is worth it, and how to keep it correct.

## Default Approach

The default is **no cache**. A cache is new state that can be wrong, and it hides a slow read instead of repairing it. Add one only when a measurement shows a repeated, expensive read. Take the first step that solves it:

1. **Remove the work.** Repair the query, add the index, read in one batch ([database.md](database.md)).
2. **`HybridCache` in the process.** It has a time limit and loads each key once, also for many callers at the same time.
3. **`HybridCache` with Redis or Valkey behind it.** Use it when the data does not fit into one process, must be shared, or must survive a restart. The calls stay the same. The store is a dependency with its own outages, so it needs an ADR.

### HybridCache

```csharp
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
```

- One class in Infrastructure owns the key, the times and the removal. An endpoint does not touch the cache.
- Cache small immutable records. A tracked entity, or an object with a connection, breaks when it is serialized or shared.
- Set `MaximumPayloadBytes` in `AddHybridCache`.
- `IMemoryCache` is for a small value that lives as long as the process, for example a parsed file. Set `SizeLimit`, a `Size` and an expiration, or it grows without end. It returns the same object to everyone, so nobody may change it. If you need a lock around it, use `HybridCache`.

### Keys

- Form: `resource:projection:version:tenant:id`. The tenant is part of every key of tenant data. Without it, one tenant reads the data of another.
- Raise the version when the cached type changes. Old entries are then never read again, and no deployment needs to empty the cache.
- Memory is the number of keys times the size. Do not cache by a value without a limit, such as a search text.
- Bring input into one form before it becomes a key, and format numbers with the invariant culture.

### Time Limits And Removal

Decide first when an entry is wrong and what removes it. If you cannot say it, do not cache.

- **By time**: the default. "This may be up to five minutes old" is a product decision. Write it down.
- **By the write**: the write calls `RemoveAsync` or `RemoveByTagAsync`. Every write path must do it, and a forgotten one leaves the entry wrong. Keep a time limit as a safety net.
- A removal reaches the shared store and this process. Another replica keeps its copy until `LocalCacheExpiration` ends. That time is your real limit.
- Entries that are loaded together get times with a random part. They would otherwise all expire at once.

### Load On The Source

`HybridCache` loads a key once in each process. With N replicas, the source can get N loads. If that is too much, you need step 3.

### Correct Without The Cache

A miss, a stale entry or an outage of the store makes a read slower, never wrong or failed. Read from the source when the store does not answer.

### What Must Never Be Cached

- The result of an authorization check. A revoked permission would continue to work. Cache the data that it reads, when a measurement asks for it.
- Tokens, keys, passwords and one-time codes.
- Personal data in a shared store without the protection and retention of the source ([data-handling.md](../../platform/process/data-handling.md)).

### Output Cache

`AddOutputCache` stores a complete response of an anonymous `GET`. It refuses requests with authentication and responses with cookies. Keep those rules. Set `SetVaryByQuery` for each parameter that changes the answer, and a tag for the removal. `UseOutputCache` goes after `UseAuthorization`. Before authentication, it does not see that a request with a cookie belongs to a user, and that user gets the anonymous page.

### Observability

Count hits, misses, evictions, load errors and the load time in the owning class. The only attribute is the name of the cache, never a key or a tenant. Without the hit rate, nobody knows whether the cache helps.

## Common Mistakes And Forbidden Patterns

- A cache without a measurement.
- A static dictionary as a cache.
- A key without the tenant.
- Redis before the query was repaired.
- An own lock for each key in place of `HybridCache`.
- A changed object that came from a cache.

## Verification And Proof

- A load test with and without the cache shows the gain. Remove a cache that shows none.
- Memory stays flat under more keys than expected.
- A write followed by a read gives the new value, or the old one only until the limit.
- Many parallel reads of one key call the source once.
- The read succeeds when the store fails.
- Two tenants with the same ID get their own data.
- Run `pwsh ./verify.ps1`.
