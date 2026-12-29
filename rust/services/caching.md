# Caching

When to cache, how to bound it, and how to keep stale data from becoming a defect.

## Default Approach

Start without a cache. A cache adds a second copy of the truth and a new way to be wrong. Fix the query, the index, and the payload first.

Add one when all of these hold:

- a measurement shows that the repeated read is the bottleneck
- readers tolerate data that is old by a stated amount
- you can say what makes an entry invalid

### In Process

Use `moka`. It bounds size and age, and it is safe to share between tasks.

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey { tenant: String, id: String }

let cache: Cache<CacheKey, Arc<Profile>> = Cache::builder()
    .max_capacity(10_000)
    .time_to_live(Duration::from_secs(60))
    .build();

let profile = cache
    .try_get_with(key.clone(), async { load(&key).await.map(Arc::new) })
    .await?;
```

- `try_get_with` runs one load per key, however many callers wait. That prevents a stampede when a popular entry expires.
- It does not store errors. The next caller tries again. If the source can fail for long, limit those attempts.
- Values are cloned on read, so store `Arc<T>`.
- Always set both a capacity and a time to live.

For one value that changes rarely, such as a key set, let one task refresh it and publish it through `tokio::sync::watch`. See [`auth/keys.rs`](../reference/exampleservice/crates/service/src/auth/keys.rs).

### Keys

- Put the tenant in every key. A missing tenant leaks data between customers.
- Use a struct as the key, not a formatted string. Two fields can then never run together.
- Add everything that changes the result: locale, role, version.
- Do not use a secret or a raw token as a key.

### Shared Cache

Use Redis or Valkey only when several replicas must share entries, or when a cold start would overload the source.

- Put a timeout on each call, shorter than reading from the source.
- Treat every cache failure as a miss. The service must work without it.
- Store a versioned type. Treat an entry that does not decode as a miss.
- Add a random amount to each expiry, so entries do not expire together.
- It is an external system that holds customer data. Apply [../operations/data-handling.md](../operations/data-handling.md).

### Invalidation

| Method | Staleness | Use it when |
|---|---|---|
| time to live | up to the limit | the default |
| invalidate after commit | short, on this replica only | writers and readers share a process |
| events | short, on every replica | an event stream already exists |

- Invalidate after the transaction commits. Before that, another request can load the old value again.
- Delete the entry. Do not write the new value, because two writers can finish in the wrong order.
- Keep a time to live even with events. An event can be lost.

### Never Cache

- authorization decisions, for longer than a revocation may take
- the result of a write
- anything whose staleness limit nobody can state

## Common Mistakes And Forbidden Patterns

- A `HashMap` in a `Mutex` with no size limit.
- A cache without a hit rate metric. Nobody knows whether it helps.
- A lock held while the value loads.
- A cache that hides a missing index.
- A cached "not found" that outlives the creation of the item. Give it a short limit.
- An assumption that invalidating here affects other replicas.

## Verification And Proof

- The pull request shows latency or load before and after.
- Metrics report hits, misses, load time, and size.
- A test starts many concurrent reads of one key and counts one load.
- A test shows that two tenants with the same id get different values.
- The service passes its tests with the cache turned off.

## Where To Go Next

- Timeouts and fallbacks: [../operations/resilience.md](../operations/resilience.md)
- Choosing a crate: [../decisions/framework-selection.md](../decisions/framework-selection.md)
