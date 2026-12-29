# Caching

When a cache is worth its cost, and how to keep it correct.

## Default Approach

The default is no cache. First fix the query, the batch, the index or the repeated work. Add a cache when a measurement shows an expensive repeated read, and the owner of the product accepts a stated staleness.

The reference service has no cache. Prove yours in your project.

### Choose The Smallest One

Stop at the first row that meets the measured need.

| Need | Use |
|---|---|
| a pure synchronous function | `functools.lru_cache(maxsize=N)` |
| results of I/O in one process | a bounded cache with an expiry time and one load for each key |
| shared entries, survival of a restart, or more data than one process can hold | Redis or Valkey, through an ADR |

### `lru_cache`

- Always set `maxsize`. Never use `functools.cache` for data of a request or a tenant.
- Never put it on an `async def`. It stores the coroutine, not the result.
- Never put it on a method. It [keeps every instance alive](https://docs.astral.sh/ruff/rules/cached-instance-method/). Ruff `B019` finds this.
- Two threads can compute the same missing entry twice.

### Expiry And Size

- Use `cachetools.TTLCache`. It [uses monotonic time](https://cachetools.readthedocs.io/en/latest/#cachetools.TTLCache) and takes a `timer` for tests. Use `LRUCache` only when a written argument shows that deletion on write makes an expiry unnecessary.
- Limit the entries and the time. `maxsize` counts entries. If their sizes differ much, give it `getsizeof`.
- An expired entry can stay in memory until the next write. Call `expire()` in a cache with few writes.
- `cachetools` is not safe for threads. Use it only on the event loop.
- Store immutable core values. Never store an ORM row, a wire model or a value that a caller can change.
- Add jitter to the expiry of entries that are loaded together.

### Keys

- Put everything into the key that changes the result: a version, the tenant, the permissions if they matter, the identifier, the variant and the options. Normalize it once.
- Never put a secret, a full URL or a request ID into a key. A hashed key is still not for a log.
- An entry never crosses a tenant. A test proves it.

### One Load For Each Key

1. Look in the cache.
2. Take the `asyncio.Lock` of the key.
3. Look again.
4. Load, within the deadline of the caller.
5. Store only a valid success.
6. Release the lock. Remove it when nobody waits.

- Limit the number of locks. Otherwise random keys fill the memory.
- Do not hold one lock for all keys during I/O.
- A cancelled load leaves no partial value, and a waiting caller then loads itself. Each caller keeps its own deadline.
- Do not cache an exception. Cache "not found" only for a short time, with the tenant in the key.

### Staleness

| Strategy | Use when |
|---|---|
| expiry | the default. The time is the staleness that the product accepts. |
| delete on write | you own every write path. Keep an expiry too. |
| a version in the key | the format or the meaning changes |

- PostgreSQL stays the source of truth. A miss, an eviction or a cache outage makes an answer slower, not wrong.
- Never let expiry alone protect authorization, money or safety.
- Serving an old value during a reload is a product decision. It needs an owned task, a maximum age and a metric.

### Redis Or Valkey

The ADR covers the topology, eviction, TLS and authentication, timeouts, the pool, key and value versions, the behavior in an outage, and rollback. Create one asynchronous client in `main.py` and close it in the lifespan. A lock, a rate limit or a session store in Redis is a separate design, not a cache.

### Metrics

Record hits, misses, stale answers, evictions, size, load time and load errors, with the name of the cache as the only identity. Never use the key or the tenant as an attribute. Do not log each hit. If the hit rate or the saved time is small, remove the cache.

## Common Mistakes And Forbidden Patterns

- A dictionary at module level as a cache.
- A cache without a measurement or a stated staleness.
- A cache error that fails a read that PostgreSQL can answer.
- Redis as the first choice.

## Verification And Proof

```bash
uv run pytest tests/unit -k cache
```

With an injected clock, prove a miss and a hit, expiry, eviction, tenant isolation, invalidation, one load for concurrent callers, a failed and a cancelled load, a caller that gives up, and a cache outage. Load more keys than fit, and show that memory stops growing. Measure the service with and without the cache.

Related: [time](../foundations/time.md), [resilience](../operations/resilience.md), [observability](../operations/observability.md).
