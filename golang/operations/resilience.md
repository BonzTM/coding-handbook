# Resilience

How the service behaves when a dependency is slow, down or overloaded. The budgets are in the [operations contract](../../platform/operations.md#deadlines).

## Default Approach

Add the controls in this order. Most services need only the first three.

### 1. Deadlines

- Each request, message and job has a deadline on its context. Each call to another system gets a shorter one.
- A client timeout is a second barrier, not the first.
- Send the remaining time to the next service. gRPC does it. In HTTP, the next service applies its own limit.

### 2. Limits

- Each pool, queue, batch and fan-out has a maximum. Work that does not fit is refused, not stored.
- Each dependency has its own client and pool, so a slow one cannot use the connections of the others.

### 3. Retries

- Retry only a transient failure of an operation that is safe to repeat: a read, or a write with an idempotency key.
- Make at most three attempts inside the deadline. Wait a random time up to a limit that doubles. Obey `Retry-After`.
- Retry in one layer. Three layers with three attempts are 27 calls.
- [add-external-client.md](../recipes/add-external-client.md) has the code. It needs no library.
- A message waits in the broker, not in a retry loop. See the [event contract](../../platform/events.md#retry-and-dead-letters).

### 4. Fallback

Decide for each dependency what the user gets when it is down: an error, an old value or a smaller answer. Write it in the [runbook](../templates/runbook.md). A dependency that is optional is not part of `/readyz`.

### 5. Load Shedding

When latency grows with load, limit the number of requests in progress with a semaphore. Refuse the rest at once with 503 and `Retry-After`. A long queue makes every request late.

### 6. Circuit Breaker

Add one only when calls to a broken dependency cost so much that the deadline does not protect you. Use `github.com/sony/gobreaker/v2` with one breaker for each dependency, and export its state.

### Rate Limits

- The gateway limits addresses. The service limits callers.
- Put the limit after authentication, and use tenant and subject as the key. Answer 429 with `Retry-After`.
- `golang.org/x/time/rate` in memory limits one instance. The total grows with the number of instances. For an exact total, use the gateway or a shared store.
- Delete idle limiters, or the map grows without end.

## Common Mistakes And Forbidden Patterns

- A call without a deadline.
- A retry of a write without a key, or of a 4xx.
- A retry without jitter. All clients then return at the same moment.
- A breaker in place of a deadline.

## Verification And Proof

- A test double that never answers: the call ends at the deadline.
- A test double that fails once: one retry. One that always fails: three attempts.
- A load test above the capacity: the accepted requests stay fast, and the others get 503 or 429.
- Stop each dependency in a test environment, and compare the behavior with the runbook.
