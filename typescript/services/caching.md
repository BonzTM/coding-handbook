# Caching

Server-side caches. The browser cache follows [frontend-data-and-state.md](frontend-data-and-state.md).

## Default Approach

WARNING: Add a cache only after you measured a latency, capacity or dependency problem, and only when you know how stale the data may be.

### Contract

Write down for each cached value: owner, source of truth, key, tenant scope, value schema, TTL, allowed staleness, invalidation trigger, size limit, behavior in an outage, and privacy class. The caller owns the policy. The adapter owns the storage. The result stays correct after a miss, a stale entry, an eviction and an outage.

### Keys And Values

- A key contains a version and every input that changes the value: tenant, locale, authorization scope and schema.
- Hash a sensitive or long part of a key. Decide how to diagnose and what a collision does.
- Store no secret, token, raw personal data or authorization decision without an approved design for encryption, retention and invalidation.
- Parse a cached value with Zod. Treat a damaged or old value as a miss, count it and write it again from the source. Never load an executable object.

### Expiry

- A TTL limits staleness. It does not replace invalidation. Data that must be correct needs explicit invalidation or write-through.
- Define what happens when the source changed and the invalidation failed.
- Add jitter to the TTL, so that entries do not expire together.
- Cache "not found" briefly. Never cache a failure or a denied request as "not found".

### Stampede

- Run one fill for each key in a process, and limit all fills together.
- A distributed lock needs an analysis of lease, fencing, timeout, crash and split brain.
- Serve stale data during a refresh only when the contract allows it. One owner refreshes.

### Outage

- A cache call has a short timeout and few retries.
- Choose: read the source, serve stale data or fail. Protect the source from the extra load.
- An in-memory cache has a limit for items and bytes. It belongs to one process, so another replica never sees its invalidation.

### Metrics

Count hits, misses, stale reads, errors, evictions, fill time and parallel fills, by cache name and result. Never use a key as an attribute. Log a hashed reference only when a diagnosis needs it.

## Common Mistakes And Forbidden Patterns

- A `Map` without a limit.
- A cache that correctness depends on.

## Verification And Proof

- Tests cover a hit, a miss, expiry, a stale read, invalidation, a damaged value and an old schema.
- Two tenants or two scopes never share a key.
- Parallel misses cause one fill.
- An outage test proves the chosen behavior and the protection of the source.
- A load test stays inside the memory and size limits.

Related: [resilience](../operations/resilience.md) and [data handling](../../platform/process/data-handling.md).
