# Async And Cancellation

Who owns a task, what stops it, and how a process ends. The [platform](../../platform/operations.md#deadlines) owns the time budgets.

## Default Approach

Use Tokio's multi-threaded runtime in services and workers. Keep `core` free of it. A command line tool that reads files needs no async runtime.

### Cancellation Is Dropping

A future can be dropped at any `.await`. A request handler is dropped when the client disconnects or a timeout fires, and the code after the current `.await` never runs. Write each async function so that a drop leaves consistent state.

- Put changes that belong together in one database transaction. A dropped transaction rolls back.
- Do cleanup in `Drop`, not in code after the `.await`.
- To finish work that must not be cut short, move it to a task that a supervisor owns.
- Do not hold partial results in local variables across an `.await` inside `select!`. It drops the branches that lose. Tokio lists [which methods are cancel safe](https://docs.rs/tokio/latest/tokio/macro.select.html#cancellation-safety): `mpsc::Receiver::recv` is, `AsyncReadExt::read_exact` is not.

Prefer `CancellationToken::run_until_cancelled` to a hand-written `select!`:

```rust
while let Some(received) = stop.run_until_cancelled(broker.receive()).await {
    handle(received).await; // finishes even when `stop` is cancelled meanwhile
}
```

The wait can be cancelled. The handling cannot. That is the usual intent of a consume loop.

WARNING: `run_until_cancelled` can return the result of a future that ended together with the cancellation. Check `stop.is_cancelled()` before you call that end too early.

### Every Task Has An Owner

Do not call `tokio::spawn` and drop the handle. A detached task can fail without notice, and shutdown does not wait for it.

| Need | Use |
|---|---|
| parts that run until the process stops | [`Tasks`](../reference/exampleservice/crates/service/src/tasks.rs) |
| several tasks that must all succeed | `JoinSet`. It aborts the rest when dropped. |
| many short tasks, or work that may end while the service continues | `TaskTracker` |
| concurrent calls inside one function | `tokio::try_join!` |
| fan-out over a list | `buffer_unordered(n)` with an explicit `n` |

### Supervision

If a long-running part returns or panics, the process stops the others, drains, and exits with a failure. The platform then restarts it. A half-working process that reports itself healthy is worse than a restart.

Such a loop runs until it is told to stop. Do not give it an iteration limit. Bound each step inside instead: each wait, retry, and batch.

### Do Not Block The Runtime

A task that does not yield blocks every other task on its thread. Spend well under a millisecond between two `.await` points.

| Work | Where |
|---|---|
| file system calls, synchronous clients, DNS through the standard library | `tokio::task::spawn_blocking` |
| CPU work longer than about a millisecond, such as password hashing | `spawn_blocking`, or a `rayon` pool that answers over a `oneshot` channel |
| a synchronous loop that runs until shutdown | a dedicated `std::thread` |

- A `spawn_blocking` closure cannot be cancelled once it starts, and the runtime waits for it at the end. Bound the work inside it. For work that must not delay the exit, use a `std::thread`.
- Limit concurrent CPU jobs with a semaphore. The blocking pool grows to 512 threads by default.

### Bound Everything

- Put a timeout on every wait for something outside the process.
- Use bounded channels. `mpsc::unbounded_channel` turns a slow consumer into memory growth. Write down where you create it what a full channel means: wait, reject, or drop.
- Limit concurrency with `Semaphore`. Acquire the permit before you accept the work.

### Locks In Async Code

- Use `std::sync::Mutex` when no `.await` happens while you hold it. It is faster, and Clippy catches misuse.
- Use `tokio::sync::Mutex` only when the lock must span an `.await`. First try a task that owns the state and publishes it through `tokio::sync::watch`, as [`auth/keys.rs`](../reference/exampleservice/crates/service/src/auth/keys.rs) does. Readers then never wait.
- Do not hold either kind across a call to a remote system. Every request that needs the lock then waits for that system.

### Graceful Shutdown

[`shutdown.rs`](../reference/exampleservice/crates/service/src/shutdown.rs) turns the first SIGTERM or SIGINT into two tokens, in this order:

1. `draining`: `/readyz` returns 503. The process still accepts work for `SHUTDOWN_DRAIN_DELAY`, because a load balancer needs time to notice.
2. `stop`: the listener closes, and consumers stop receiving.
3. Requests, messages, and loops finish their current step, within `SHUTDOWN_GRACE`. What remains is cancelled, and the process exits with a failure.
4. The database pool closes, and the telemetry is flushed. Both have a limit, because a request that did not finish still holds a connection.

- Install the signal handlers before any other work, also in `migrate`. Process 1 of a container ignores a signal that has no handler.
- A second signal ends the process at once. Tokio keeps its handler installed after the first one, so the default behavior does not return by itself.
- `axum::serve(...).with_graceful_shutdown(...)` waits for open connections with no time limit. Put a timeout around it.

The times must fit the platform. See [deployment.md](../operations/deployment.md#graceful-shutdown-and-termination).

### Async Function Signatures

- Spawned futures must be `Send + 'static`. Clone the `Arc` before the `async move` block.
- Accept async closures as `impl AsyncFn(...)`.
- Do not make a function `async` when it never awaits. Pedantic Clippy reports it.
- Avoid a `Stream` implementation by hand. Use an `async` function that returns one item, or a channel.
- Clippy reports a future that is too large for the stack, such as the one of a whole process. Use `Box::pin`.

## Common Mistakes And Forbidden Patterns

- `std::thread::sleep`, `std::fs`, or a blocking client inside an async function.
- `block_on` inside async code. It panics or deadlocks.
- A read-modify-write sequence with an `.await` in the middle and no transaction or lock.
- A `select!` loop that restarts a future that is not cancel safe.
- A database pool closed before requests have drained.
- `sleep` used to wait for another task.

## Verification And Proof

- A test cancels the token and asserts that the loop returns. See [`tasks.rs`](../reference/exampleservice/crates/service/src/tasks.rs).
- `abandoned_requests_are_still_counted` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs) drops a request early.
- `new_requests_are_served_during_the_drain_delay` in [`process.rs`](../reference/exampleservice/crates/service/tests/it/process.rs) sends SIGTERM to the built binary and checks the exit status.
- Tests that depend on time run with `#[tokio::test(start_paused = true)]`.

If you cannot say who owns a task and what stops it, the design is not finished. Add a loop with [add-background-worker.md](../recipes/add-background-worker.md).
