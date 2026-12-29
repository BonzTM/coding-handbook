# Resilience

How a service behaves when a dependency is slow or down. The [deadlines](../../platform/operations.md#deadlines) belong to the platform. [add-external-client.md](../recipes/add-external-client.md) has the code.

## Default Approach

Give every HTTP client the standard handler of `Microsoft.Extensions.Http.Resilience`. It applies these controls, from outside to inside:

| Order | Control | Protects against | Package default | Set to |
|---|---|---|---|---|
| 1 | concurrency limit | one slow dependency that takes all resources | 1000 calls, no queue | the capacity of the dependency |
| 2 | total timeout | retries that never end | 30 s | less than the deadline of the request |
| 3 | retry | a short failure | 3 retries, 2 s base delay | 2 retries, 200 ms |
| 4 | circuit breaker | calls to a dependency that is down | 10% failures of at least 100 calls in 30 s, 5 s break | keep it until you measure |
| 5 | attempt timeout | one call that hangs | 10 s | 3 s |

WARNING: `MaxRetryAttempts` counts the retries **after** the first attempt. Three attempts in total need the value 2.

- Change the options of the handler. Do not put a second retry around it. Two layers with three attempts each make nine calls.
- Another library or an own pipeline needs an ADR.
- The database and the broker need the same controls from their own clients: command timeouts, the execution strategy ([database.md](../services/database.md)) and the retry schedule of events ([eventing-and-messaging.md](../services/eventing-and-messaging.md)).

### Timeouts

- Every external call has one. A call without a timeout holds a request, then a connection, then the pool.
- 3 seconds for an attempt is the start value. When you know the real latency of the dependency, use it, and keep the total inside the deadline.
- The inbound deadline (`UseRequestTimeouts`) contains all calls of the request. When you call two dependencies one after the other, both together must fit.
- Pass the `CancellationToken`. A timeout that nobody observes stops nothing.
- Set `HttpClient.Timeout` to infinite. It would end the pipeline from outside.

### Retries

- Retry only what is safe to repeat: a read, or a write with an idempotency key. The handler also retries `POST` by default, so call `Retry.DisableForUnsafeHttpMethods()`. After a timeout, you do not know whether the payment happened.
- The handler retries network errors, 408, 429 and 5xx. A 400, 401, 403, 404 or 422 fails again in the same way.
- Keep the exponential delay and the jitter. Clients that retry at the same moment turn a short failure into an outage.
- The handler follows every `Retry-After`. A wait that ends after the total timeout holds the request for nothing. [RetryInsideTheTotalTimeout](../recipes/add-external-client.md#steps) ends such a call at once.
- Only the layer next to the dependency retries.
- An own loop has a maximum, a total time, jitter and a token.

### Circuit Breakers

- An open breaker fails at once, and gives the dependency time to recover. After the break, one call tests it.
- It throws `BrokenCircuitException`. Like the timeout and the full limit, it is an `ExecutionRejectedException`. The client [translates it](../recipes/add-external-client.md#steps), so the answer is 503 `dependency_unavailable` or a reduced one, never a 500.
- Decide for each dependency what the caller gets: an old value from the cache, an answer without that part, or a fast 503.
- Alert when a breaker stays open.

### Isolation

- One typed client for each dependency. Each has its own connections, limit and breaker, so a slow dependency cannot take the others down.
- `MaxConnectionsPerServer` of `SocketsHttpHandler` has no limit by default. Set it when the dependency limits its connections.
- Never create `new HttpClient()` for a call. It uses up the sockets.

### Rate Limits And Load Shedding

- [http-services.md](../services/http-services.md#limits) has the inbound limits: requests in progress for each instance, and a rate for each caller.
- Refuse at once. A long queue makes every request slow, and the clients have gone when their turn comes.
- Protect the requests that already run. Refuse the new ones.

### Hedging

The hedging handler sends a second request when the first is slow. Use it only for reads that need a short tail latency. Decide it for each client, and write the reason into the README, because it adds load to a dependency that is already slow.

## Common Mistakes And Forbidden Patterns

- A client without the handler.
- A retry of a write without a key.
- A total timeout above the inbound deadline.
- A queue without a limit.
- One client for all dependencies.
- An attribute with the URL or the request ID on a retry metric. Use the name of the dependency.

## Verification And Proof

- A dependency that hangs fails inside the budget, not after a default.
- A failing `GET` makes three calls, and a failing `POST` one. Count them in a stub handler.
- A 400 makes one call. So does a 503 with a `Retry-After` that does not fit.
- After enough failures, the next call fails without reaching the stub.
- A load test above the capacity gives fast 503 answers, and the accepted requests stay fast.
- The metrics of the meter `Polly` show attempts and breaker changes for each dependency.
- The handler takes its clock from the container. With a `FakeTimeProvider` that stands still, a retry waits forever. Use short real waits, or advance the clock.
- Run `pwsh ./verify.ps1`.
