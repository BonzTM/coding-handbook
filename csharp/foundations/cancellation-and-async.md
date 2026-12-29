# Cancellation and Async

How to pass a cancellation token, own a task, bound parallel work and stop.

## Default Approach

- Take `CancellationToken cancellationToken` as the last parameter of every method that waits (CA1068). Pass it to every call (CA2016). Never replace it with `CancellationToken.None` on the way.
- In a handler, the token is the disconnect of the client or the deadline. In a `BackgroundService`, it is `stoppingToken`.
- Asynchronous code is asynchronous to the end. `.Result`, `.Wait()`, `.GetAwaiter().GetResult()` and `Task.Run(...).Result` are forbidden. They hold a thread while the continuation needs one.
- `async void` is forbidden. Its exception ends the process, and nobody can await it.

### Cancellation Semantics

```csharp
using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
timeout.CancelAfter(TimeSpan.FromSeconds(3));
var quote = await pricing.GetQuoteAsync(sku, timeout.Token);
```

- Give every external call a timeout, linked to the token of the caller. Do not replace one with the other.
- Dispose each `CancellationTokenSource`. It holds a timer.
- Call `ThrowIfCancellationRequested()` in a loop without a wait.
- `OperationCanceledException` is the normal result of a cancellation. Let it pass to the boundary. Do not log it as an error when the caller cancelled.
- One statement may ignore the token when it must finish, for example the settlement of a message. Give it its own timeout and a comment. Never ignore the token in a complete method.

### ConfigureAwait Policy

- A service has no synchronization context, so `ConfigureAwait(false)` changes nothing there. It is not required in application code.
- A library that others use needs it on every `await`. The `library` shape turns CA2007 on for it.
- It never repairs a deadlock. Remove the blocking call.

### Primitive Selection

| Use | When | Not for |
|---|---|---|
| `Channel<T>` | handing work from producers to a consumer | protecting state |
| `lock` on a private `Lock` field | a short section without a wait | a section with `await`, which does not compile. Never lock on `this`, a type or a string. |
| `SemaphoreSlim` with `WaitAsync` | one at a time around asynchronous work, or a limit for calls | what a channel shows better |
| `Interlocked`, `Volatile` | one word | state with several fields |
| `Parallel.ForEachAsync` | a batch with a limit | work that needs an order |
| `Task.WhenAll` | a few fixed tasks | a number that the input decides |

Release a semaphore in `finally`. Pass the token to `WaitAsync`.

### Task Ownership Rules

- Every task has an owner that awaits it: the request, a group, or a hosted service.
- Every loop has a reason to end: the token, a finished channel or a count.
- `_ = DoWorkAsync();` is forbidden. Its exception disappears, nothing cancels it, and the shutdown does not wait. When work outlives the request, put it into a bounded channel that a `BackgroundService` reads ([add-background-worker.md](../recipes/add-background-worker.md)). When it must survive a restart, use the outbox ([eventing-and-messaging.md](../services/eventing-and-messaging.md#outbox-and-relay)).
- An exception that leaves `ExecuteAsync` stops the host. Keep that. A dead worker must not look healthy.
- Since .NET 10, the host runs the complete `ExecuteAsync` on a background task ([breaking change](https://learn.microsoft.com/dotnet/core/compatibility/extensions/10.0/backgroundservice-executeasync-task)). Remove an `await Task.Yield()` at its start. Work that must finish before the host is ready belongs in `StartAsync`.

### Channels

```csharp
Channel.CreateBounded<ConfirmationEmail>(new BoundedChannelOptions(capacity: 1_000)
{
    FullMode = BoundedChannelFullMode.Wait,
    SingleReader = true,
});
```

- Every channel is bounded. An unbounded one grows until the memory ends.
- `Wait` slows the producer down. `DropOldest` and `DropWrite` lose data, which suits telemetry only.
- The reader catches the failure of one item, logs it once and continues. It lets `OperationCanceledException` pass.

### Bounded Parallelism And Streams

```csharp
var options = new ParallelOptions { MaxDegreeOfParallelism = 8, CancellationToken = cancellationToken };
await Parallel.ForEachAsync(orderIds, options, async (id, token) => await reconciler.ReconcileAsync(id, token));
```

- Set the limit to what the dependency can take. The default follows the number of processors, which has nothing to do with it.
- Use the token that the body receives.
- Stream a large result with `IAsyncEnumerable<T>`. Mark the token of an iterator with `[EnumeratorCancellation]`, and pass one with `WithCancellation`.

### Thread-Pool Starvation

A blocked thread waits for a continuation that has no free thread. The signs are slow responses with little CPU, a thread count that rises by one or two each second, and timeouts in groups. More threads do not help. Remove the blocking call. `dotnet-counters` shows the queue length and the thread count.

### Graceful Shutdown And Draining

The [platform](../../platform/operations.md#deadlines) sets the order and the budgets. .NET runs it like this:

1. `IHostedLifecycleService.StoppingAsync` runs first, while everything still works. `DrainGate` fails readiness there and waits for the drain delay. Liveness stays green, or the platform kills the process in the drain.
2. The hosted services stop in reverse order of registration. Kestrel stops first: it closes the listener and waits for accepted requests. Each `BackgroundService` gets its `stoppingToken`.
3. `HostOptions.ShutdownTimeout` ends the wait. It counts from step 1, so it is the drain delay plus the in-flight budget. Kestrel then aborts what remains.
4. The container disposes the singletons. The telemetry providers flush there.

- Stop the producer of a channel before its consumer: register the consumer first. What remains in memory is lost, so work that must survive belongs in the outbox.
- Do not register the drain on `ApplicationStopping`. The callback cannot delay the listener.
- Do not pass `stoppingToken` to work that is already accepted. Give that work its own timeout inside the budget. The token ends only the wait for the next item.
- Never call `Environment.Exit`, and write no signal handler. The host handles SIGTERM and Ctrl+C on every system.
- [deployment.md](../operations/deployment.md#graceful-shutdown-and-termination) has the settings.

## Common Mistakes And Forbidden Patterns

- A token that a method accepts and does not pass on.
- A new token source in place of the token of the caller.
- `Task.WhenAll` over a list whose size the client decides.
- A wait inside a semaphore without `finally`.
- A loop whose `Task.Delay` has no token. The shutdown then waits for the timeout.
- Parallel work that hides slow code. Measure first.

## Verification And Proof

.NET has no race detector. The proof is the construction: immutable messages, one writer, a named lock for shared state. Tests add to it:

- Each external call has a test for its timeout.
- Each worker has a stop test: the item in progress finishes, no other starts, and the stop ends in its budget.
- A SIGTERM during a slow request loses nothing.
- State that several threads share has a stress test with `Parallel.ForEachAsync` that checks the invariant afterwards.
- You can name the owner of each task and how it stops.
- Run `pwsh ./verify.ps1`. CA2016, CA1849, CA2012 and CA2008 find wrong tokens and blocking calls. They find no race.
