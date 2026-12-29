# Resilience

Timeouts, retries, overload and degradation.

## Default Approach

Bound every external operation, and derive each limit from the end-to-end budget.

### Budgets

The [operations contract](../../platform/operations.md#deadlines) sets the defaults.

- The inbound request, the job or the shutdown owns the total. A call to a dependency gets the caller's signal and a shorter timeout, which leaves time for mapping and cleanup.
- Set the connect, response, statement and lock timeouts where the client supports them.
- A longer timeout does not repair a dependency or add capacity.

### Retries

- Retry only a failure that you classified as transient, and only an operation that is idempotent or has an idempotency key.
- Use a fixed number of attempts, exponential backoff with jitter, and the time that the caller has left. Follow `Retry-After` only when the wait fits. Copy [retry.ts](../reference/exampleservice/src/lib/http/retry.ts).
- Never retry validation, authentication, authorization, most conflicts, a cancellation or an unknown failure.
- Retry in one layer only. Two layers multiply the calls.
- Record the attempts and the final result once.

An event consumer follows the [event contract](../../platform/events.md#retry-and-dead-letters) instead.

### Concurrency

- Limit requests, dependency calls, jobs, pages, batches, streams and worker threads.
- At the limit, reject early, drop optional work or make the caller wait within a bound. Never collect work in memory.
- An HTTP service refuses a request above `HTTP_CONCURRENCY` with 503 `overloaded` and `Retry-After`. Copy [concurrency-limit.ts](../reference/exampleservice/src/api/concurrency-limit.ts). It lets the probes pass, and a refusal causes no error record.
- The queue size and the overflow behavior are part of the contract of the service.
- Protect a scarce pool from one tenant, route or job type.

### Circuit Breakers

- Add one only when timeout, retry and concurrency limits are not enough.
- Define the failure window, the threshold, the pause, the test calls and the metrics. The fallback must be safer than the failed call.
- Give a dependency its own pool or limit when its failure must not spread. This costs resources, so prove the need under load.

### Rate Limits And Load Shedding

Use `@fastify/rate-limit`. Register it after authentication, and count by tenant and subject. It counts in memory for each replica, so it protects one process. The gateway owns the limit for the whole service.

- Define the identity, scope, algorithm, burst, response and retry advice. Trust a forwarded address only from a [known proxy](security.md#audit).
- Shed load by a measured signal: queue depth, event-loop delay, wait for the pool or memory. Reject before the expensive work.

### Degradation

- A fallback is a decision of the product: stale data, a partial response, deferred work or a clear "unavailable". Never return an empty or invented success.
- Define the recovery and the consistency after the dependency returns.
- A fallback gets the same security, validation, telemetry and tests.

## Common Mistakes And Forbidden Patterns

- A call without a timeout, or nested timeouts above the budget of the caller.
- An endless retry, or a retry with a fixed delay.
- A breaker or a fallback without metrics.

## Verification And Proof

- Fault tests cover a timeout, an abort, a reset, a malformed response, exhausted retries, saturation, a cache failure, a redelivery and a shutdown during work.
- The attempts and the elapsed time stay inside the budget. A retry never repeats a durable effect.
- A load test shows the throughput, the queue limit, the tail latency, the overload response and the recovery.
- Breaker tests cover closed, open, half-open, recovery and a failed fallback.
- The dashboard shows saturation, retries, shed work, fallbacks and the result of each dependency.

Related: [async and cancellation](../foundations/async-and-cancellation.md), [caching](../services/caching.md), and [operability](../../platform/process/operability.md).
