# Context And Concurrency

Who owns a goroutine, how it stops, and how the process shuts down.

## Default Approach

### Context

- `ctx context.Context` is the first parameter of every function that does I/O or waits.
- Only `main`, a test and a detached cleanup create a root context. All other code passes on the context of its caller. Otherwise the deadline, the caller and the trace are lost.
- Do not store a context in a struct. An adapter for an interface that returns a context, such as a gRPC stream, is the exception.
- A context carries the caller, the request ID and the trace. It does not carry a dependency, a logger or a setting.
- Use an unexported key type, a `WithX` function and an `XFrom` function that reports absence. [identity.go](../reference/exampleservice/internal/core/identity.go) shows the form.
- Use `context.WithoutCancel` for work that must finish after its caller left, such as a shutdown. Then add a new timeout.

### Goroutines

- Every goroutine has an owner that waits for it, and a condition that ends it.
- Start siblings that fail together with `errgroup`. Start siblings without errors with `sync.WaitGroup.Go`.
- A request handler does not start work that outlives the request. Write the work to the outbox or give it to a supervised worker.
- Do not add goroutines to speed up code that nobody measured. Fix the query or the algorithm first.
- Bound every fan-out. `errgroup.SetLimit` is sufficient for most.
- Recover a panic at the boundary of a unit of work: a request, a call or a message. A panic in a goroutine without a recovery ends the process.

| Primitive | Use |
|---|---|
| channel | hand over a value or signal an event |
| `sync.Mutex` | protect state in memory. Do no I/O while you hold it. |
| `atomic` types | one counter, flag or immutable snapshot |
| `errgroup` | parallel work with one result |

`time.After` in a `select` is correct. The garbage collector reclaims a timer that nothing references.

### Shutdown

[internal/runtime/process.go](../reference/exampleservice/internal/runtime/process.go) implements the [order and budgets of the platform](../../platform/operations.md#deadlines) for servers, workers and background tasks:

1. Return 503 from `/readyz`, and continue to accept work for the drain delay. `/livez` stays 200. A failed liveness probe makes the platform kill the instance before its requests finish.
2. Stop accepting.
3. Let the accepted work finish. Its context is not cancelled yet.
4. Cancel what is left at the end of the grace period.
5. Stop the background tasks. Close the resources. Flush telemetry last.

- A step that takes too long is a warning. The next step still runs. A failed drain must not skip the telemetry flush.
- The signal context starts the shutdown. It must not be the parent of a request context.
- The second signal ends the process at once. `context.AfterFunc(ctx, stop)` restores the default handling after the first one.
- All closers share one budget, so an unreachable collector cannot hold the process.

## Common Mistakes And Forbidden Patterns

- A listener that closes at the same moment as readiness changes.
- `server.Shutdown(ctx)` with the context that the signal cancelled. It returns at once.
- `grpc.Server.GracefulStop` without a time limit.
- A goroutine from a handler that nobody waits for.
- A retry loop or a poll loop that ignores `ctx.Done()`.

## Verification And Proof

- `make race` passes.
- Test time with `testing/synctest`. It runs a shutdown of 25 seconds in milliseconds and fails when a goroutine stays blocked. [process_test.go](../reference/exampleservice/internal/runtime/process_test.go) covers each step.
- Send `SIGTERM` to the built binary during a slow request. Confirm the steps above.
