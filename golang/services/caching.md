# Caching

When a cache is worth its cost, and how to keep it correct.

## Default Approach

**The default is no cache.** A cache adds stale data, memory use and a new failure. Measure first. Then take the first step that is sufficient:

1. Remove the work: add the index, fix the query, batch the calls.
2. Collapse equal loads that run at the same time with `singleflight`.
3. Keep results in the process, with a limit on entries and on age.
4. Use an external cache when several instances must share the data or when it must survive a restart. It is a dependency with its own outages. Record an ADR.

### In-Process Cache

```go
type Loader struct {
	cache *expirable.LRU[string, User] // expirable.NewLRU[string, User](1000, nil, time.Minute)
	loads singleflight.Group
	users UserStore
}

func (l *Loader) Get(ctx context.Context, id string) (User, error) {
	if u, ok := l.cache.Get(id); ok {
		return u, nil
	}
	// The load serves every waiting caller, so the first caller must not cancel it.
	load := l.loads.DoChan(id, func() (any, error) {
		ctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), 3*time.Second)
		defer cancel()
		u, err := l.users.Load(ctx, id)
		if err == nil {
			l.cache.Add(id, u)
		}
		return u, err
	})
	select {
	case result := <-load:
		u, _ := result.Val.(User)
		return u, result.Err
	case <-ctx.Done():
		return User{}, ctx.Err()
	}
}
```

- `expirable` is a package of `github.com/hashicorp/golang-lru/v2`. The plain `lru.Cache` has no age limit.
- Put the tenant in the key of tenant data.
- Return a copy, or a value that nobody changes.
- One type owns the cache. No other code writes to it.

### Correctness

- Write down how old a value may be. That number is the age limit, and it is a product decision.
- An in-process cache cannot be cleared on other instances. Choose the age limit so that this is acceptable.
- An external cache can be cleared on a write. Clear it after the commit, and keep an age limit for the write path that somebody forgets.
- A miss, an error or an outage of the cache reads from the source. It must never fail the request.
- In an external cache, spread the expiry of entries that you load together, or they all expire together. `expirable` has one age limit for all entries. There, `singleflight` protects the source.
- Never cache an authorization decision for longer than you accept a revoked permission.

### Metrics

Record hits, misses, evictions, the number of entries and the load time, with the name of the cache as the only attribute.

## Common Mistakes And Forbidden Patterns

- A map without a limit.
- A key with too many values. The cache then evicts everything and hits nothing.
- A cache that hides a slow query which still runs on every miss.
- A cached error without a short age limit.

## Verification And Proof

- A load test with and without the cache shows the gain. Remove a cache without one.
- Fill the cache beyond its limit with different keys. The memory stays flat, and the evictions rise.
- Many callers for one key cause one load.
- The first caller cancels, and the others still get the value.
- The source changes, and the value is new after the age limit. Test this with `testing/synctest`.
- The cache fails, and the read still returns the value.
