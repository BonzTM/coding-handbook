# Resilience

Limits and failure behavior for dependencies and overload.

## Default Approach

[Platform operations](../../platform/operations.md#deadlines) owns the budgets. [`clients/catalog.py`](../reference/exampleservice/src/exampleservice/clients/catalog.py) is the pattern.

### Plan The Failures First

Fill in this table for each dependency before you write the client.

| Failure | Limit | Class | Behavior | Proof |
|---|---|---|---|---|
| cannot connect | connect and total timeout | transient | retry, then 503 | transport fake |
| slow or hung | attempt and total timeout | transient | cancel, release the slot | hanging handler |
| 429 or 503 | attempts and total | transient | honor `Retry-After`, then 503 | response sequence |
| other 5xx | one attempt, or an allowlist | by status | 503 | response matrix |
| 4xx, malformed or oversized body | one attempt | permanent | stable error | response matrix |
| full semaphore or pool | total timeout | overload | 503 | concurrent calls |
| database outage | connect and pool timeout | outage | 503, not ready, resume | stopped container |

### Order Of One Call

1. the total timeout
2. the wait for a semaphore slot
3. the attempts, each with its own timeout
4. backoff between attempts, inside the total

A total that starts after the wait does not limit anything under load. The timeout of `httpx2` limits each phase, such as one read, and not the call. Only `asyncio.timeout()` limits a slow stream.

### Retries

- Retry only an idempotent call, and only 429, 502, 503, 504 or a transport failure.
- Use exponential backoff with full jitter: wait `uniform(0, min(cap, base * 2**attempt))` seconds. A fixed delay plus a little jitter keeps the callers in step. Honor `Retry-After` when it fits in the total. If it does not fit, end the call at once.
- Write the small loop yourself and inject clock, sleep and random source. Tenacity needs an ADR.
- A timeout after a write is ambiguous. Send an idempotency key, or do not retry.
- Retry in one layer only.
- Record calls, duration and retries with `DependencyMetrics`.

### Limits

| Resource | Limit |
|---|---|
| requests in the process | `AdmissionMiddleware`, which answers 503 |
| request body | `BodyLimitMiddleware` |
| calls to one dependency | a semaphore and the client's connection limit |
| response body | `get_bounded()` |
| database | pool size, no overflow, a short pool timeout |
| background work | one pass at a time, with a batch size |

Size them together for the maximum number of replicas. A queue also needs a size, a time limit to enter, a rule for overflow, and a place in the drain. Reject early, before you parse a large body or start other work. Finish admitted work first.

### Degradation

- A required dependency that fails gives 503 with `Retry-After`. Map it once, in the adapter.
- A fallback or stale value needs a product decision and a visible mark.
- Do not add a circuit breaker by default. Timeouts, limits and bounded retries come first. An ADR names the measured failure that they did not contain, the failure window, the open, half-open and closed rules, the cooldown, the fallback, and how operators see the state. A breaker in one process says nothing about the others. It never replaces a timeout. Put it between the semaphore and the attempts. Inside the attempts, the loop retries against an open breaker.

## Common Mistakes And Forbidden Patterns

- A wait for a call, a lock, a queue, a statement or a subprocess without a timeout.
- A new full timeout for each retry.
- A retry of a 4xx, a parse error or a non-idempotent write.
- A shared semaphore for unrelated dependencies.
- `asyncio.gather()` over input of any size.

## Verification And Proof

```bash
uv run pytest tests/unit/clients
```

Use an injected clock. Prove each retryable and permanent outcome, exhaustion, a full semaphore and an oversized response. After a timeout, no task, connection or slot stays in use. Test the limits together with a load test against a deployed environment.

Related: [add external client](../recipes/add-external-client.md), [concurrency and asyncio](../foundations/concurrency-and-asyncio.md).
