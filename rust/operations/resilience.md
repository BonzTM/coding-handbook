# Resilience

How a service behaves when a dependency is slow, failing, or overloaded. [Deadlines](../../platform/operations.md#deadlines) has the shared budgets.

## Default Approach

Add protections in this order. Stop when the risk is covered.

1. A timeout on every outside call.
2. A limit on concurrent work.
3. Retries for calls that are safe to repeat.
4. A circuit breaker, only when a real failure showed the need.

### Timeouts

- A call without a limit can hold a task, a connection, and a pool slot for ever.
- Set one deadline for the whole operation. Attempts and waits must fit inside it.
- Order the limits from the inside out. Each one is shorter than the next: lock wait 2 s, pool wait 3 s, statement 5 s, request 10 s, shutdown grace 15 s, platform grace 30 s. The configuration checks the pairs that it can see. These are start values. Change one when you know the real latency, and keep the order.
- `reqwest` has no timeout by default. Set `connect_timeout` and `timeout` when you build the client.
- Do not put `timeout` around work that must be recorded, such as a transaction that has already sent something. It drops the commit too. Check the elapsed time between two steps.

### Retries

Retry only when the operation is safe to repeat and the failure can go away.

| Retry | Do not retry |
|---|---|
| connection refused or reset, timeout, 429, 502, 503, 504 | any other status, invalid data |
| a read, or a write with an idempotency key | a write without one |

- Use exponential backoff with full jitter.
- Limit the attempts and the total time. The check for the end of an outage in an event consumer is the one exception. See [eventing-and-messaging.md](../services/eventing-and-messaging.md#consume).
- Follow `Retry-After` only when the wait fits the deadline. Otherwise return the failure at once.
- Retry in one layer. Three layers with three attempts each make 27 calls.
- Count retries in a metric. A rising count is an early warning.

Write the loop by hand. It is about ten lines, and every rule is visible. [add-external-client.md](../recipes/add-external-client.md) has a complete client.

### Limiting Work

An overloaded service must refuse work quickly. A queue makes every request slow.

- [`protect.rs`](../reference/exampleservice/crates/service/src/http/protect.rs) rejects a request at once with 503 and `Retry-After` when `HTTP_MAX_CONCURRENT_REQUESTS` are in progress. The probes do not count. Set the limit from a load test.
- Prefer the gateway for rate limits, because it sees all replicas. In the process, use `governor` with a key for each caller, limit how many keys it holds, and return 429 with `Retry-After`.
- Give each dependency its own client, limit, and timeout. A `Semaphore` in front of a slow one keeps it from using every task.

### Circuit Breakers

Timeouts, limits, and a retry budget cover most cases. Add a breaker when a dependency fails for minutes at a time and each attempt is expensive. Record the decision, and export its state as a metric.

### Degrading

Decide for each dependency what the service does without it, and write it in the [runbook](../templates/runbook.md).

| Dependency | When it fails |
|---|---|
| primary database | return 503 and leave the rotation |
| identity provider | known keys work for up to 24 hours |
| cache | read from the source |
| recommendations, enrichment | return the response without them |
| audit store | decide per action; a regulated write may have to fail |

## Common Mistakes And Forbidden Patterns

- A client built with `Client::new()` and no timeout.
- A fixed delay between attempts, or a loop that ignores the caller's deadline.
- An unbounded channel or queue.
- A timeout longer than the caller's own.
- `tokio::time::timeout` around `spawn_blocking`. The timeout returns, and the work continues.

## Verification And Proof

- A test calls a server that never answers and checks the elapsed time.
- A test counts the attempts and checks that the last error is returned.
- `a_request_over_the_limit_is_rejected_at_once` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs) sees a fast 503.
- A load test at twice the expected peak shows stable latency for accepted requests.
- Someone stopped each dependency in a test environment and compared the result with the runbook.
