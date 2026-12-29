# Resilience

How a service behaves when a dependency is slow, failing, or overloaded.

## Default Approach

Add protections in this order. Stop when the risk is covered.

1. A timeout on every outside call.
2. A limit on concurrent work.
3. Retries for calls that are safe to repeat.
4. A circuit breaker, only when a real failure showed the need.

### Timeouts

- Give every call to another system a time limit. A call without one can hold a task, a connection, and a pool slot forever.
- Set one deadline for the whole operation. Attempts and waits must fit inside it.
- Order the limits from the inside out: lock wait, pool wait, statement or outbound attempt, request, shutdown grace, platform grace. Each one is shorter than the next.
- `reqwest` has no timeout by default. Set `connect_timeout` and `timeout` when you build the client.

The references use these values. Change them with your own measurements.

| Limit | Default |
|---|---|
| lock wait | 2 s |
| pool wait | 3 s |
| statement | 5 s |
| request | 10 s |
| shutdown grace | 15 s |
| platform grace | 30 s |

### Retries

Retry only when both are true: the operation is safe to repeat, and the failure can go away.

| Retry | Do not retry |
|---|---|
| connection refused or reset, timeout, 502, 503, 504, 429 | any other 4xx, invalid data |
| a read, or a write with an idempotency key | a write without one |

- Use exponential backoff with full jitter.
- Limit the attempts and the total time. An event consumer is the one exception. It waits for storage as long as the outage lasts. See [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md#retries-and-dead-letters).
- Honor `Retry-After`.
- Retry in one layer. Three layers with three attempts each make 27 calls.
- Count retries in a metric. A rising count is an early warning.

[../recipes/add-external-client.md](../recipes/add-external-client.md) has a complete client. Write the loop by hand. It is about ten lines, and every rule is visible.

### Limiting Work

An overloaded service must refuse work quickly. A queue that grows makes every request slow.

The HTTP reference already limits connections, body size, request time, and pool size. To also limit concurrent requests:

```rust
let limited = router.layer(
    ServiceBuilder::new()
        .layer(HandleErrorLayer::new(async |_: BoxError| StatusCode::SERVICE_UNAVAILABLE))
        .layer(LoadShedLayer::new())
        .layer(GlobalConcurrencyLimitLayer::new(limit)),
);
```

`LoadShedLayer` rejects a request at once when the limit is reached. Without it, requests wait. Send `Retry-After` with the 503.

Do not apply this layer to the probes. Set the limit from a load test.

### Rate Limits

- Prefer the gateway. It sees all replicas.
- In the process, use `governor` with a key for each caller or tenant. Limit how many keys it holds.
- Return 429 with `Retry-After`.

### Bulkheads

Give each dependency its own client, limit, and timeout. A `Semaphore` in front of a slow dependency keeps it from using every task.

### Circuit Breakers

Timeouts, limits, and a retry budget cover most cases. Add a breaker when a dependency fails for minutes at a time and each attempt is expensive. Record the decision. Export its state as a metric.

### Degrading

Decide for each dependency what the service does without it:

| Dependency | When it fails |
|---|---|
| primary database | return 503 and leave the rotation |
| cache | read from the source |
| recommendations, enrichment | return the response without them |
| audit store | decide per action; a regulated write may have to fail |

Write the choice in the [runbook](../templates/runbook.md).

## Common Mistakes And Forbidden Patterns

- A client built with `Client::new()` and no timeout.
- A retry of a `POST` without an idempotency key.
- A fixed delay between attempts.
- A retry loop that ignores the caller's deadline.
- An unbounded channel or queue.
- A timeout longer than the caller's own.
- `tokio::time::timeout` around `spawn_blocking`. The timeout returns, and the work continues.

## Verification And Proof

- A test calls a server that never answers and checks the elapsed time.
- A test counts the attempts and checks that the last error is returned.
- A test sends more requests than the limit and sees fast 503 responses.
- A load test at twice the expected peak shows stable latency for accepted requests.
- Someone stopped each dependency in a test environment and compared the result with the runbook.

## Where To Go Next

- Cancellation when a timeout fires: [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md)
- Consumer retries: [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md)
