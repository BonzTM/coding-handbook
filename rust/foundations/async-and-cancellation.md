# Async And Cancellation

Task ownership, cancellation, and shutdown rules for Tokio code that behaves correctly under load and when it stops.

## Default Approach

Use Tokio's multi-threaded runtime in services and workers. Keep `core` free of it. A command line tool that reads files needs no async runtime at all.

Three facts drive every rule here:

1. A future does nothing until it is polled.
2. A future can be dropped at any `.await`. That is how Rust cancels work.
3. A task that does not yield blocks every other task on its thread.

### Cancellation Is Dropping

A request handler is dropped when the client disconnects or a timeout fires. Code after the current `.await` never runs. Write each async function so that a drop at any `.await` leaves consistent state.

- Put changes that belong together in one database transaction. A dropped transaction rolls back.
- Do cleanup in `Drop`, not in code after the `.await`.
- To finish work that must not be cut short, move it to a task that a supervisor owns. The task then outlives the request.
- Do not hold partial results in local variables across an `.await` inside `select!`.

`tokio::select!` drops the branches that lose. A branch is safe there only if dropping it loses nothing. The Tokio documentation lists [which methods are cancel safe](https://docs.rs/tokio/latest/tokio/macro.select.html#cancellation-safety). For example, `mpsc::Receiver::recv` is safe and `AsyncReadExt::read_exact` is not.

Prefer `CancellationToken::run_until_cancelled` to a hand-written `select!`:

```rust
while let Some(received) = stop.run_until_cancelled(broker.receive()).await {
    handle(received).await; // finishes even when `stop` is cancelled meanwhile
}
```

The wait can be cancelled. The handling cannot. That is the usual intent of a consume loop.

### Every Task Has An Owner

Do not call `tokio::spawn` and drop the handle. A detached task can fail without notice, and shutdown does not wait for it.

| Need | Use |
|---|---|
| several tasks that must all succeed | `JoinSet`. It aborts the rest when dropped. |
| many short tasks that only need to finish before exit | `TaskTracker` |
| concurrent calls inside one function | `tokio::try_join!` or `futures::stream::buffer_unordered` |
| fan-out over a list | `buffer_unordered(n)` with an explicit `n` |

### Supervision

[`exampleworker`](../reference/exampleworker/crates/service/src/lib.rs) puts its long-running tasks in one `JoinSet`. If any task returns or panics, the process stops the others, drains, and exits with a failure. The platform then restarts it. A half-working process that reports itself healthy is worse than a restart.

Long-running loops run until they are told to stop. Do not give them an iteration limit. Bound each step inside the loop instead: each wait, retry, and batch.

### Do Not Block The Runtime

An async worker thread must return to the scheduler often. As a rule, spend well under a millisecond between two `.await` points.

| Work | Where |
|---|---|
| file system calls, synchronous clients, DNS through the standard library | `tokio::task::spawn_blocking` |
| CPU work longer than about a millisecond | `spawn_blocking`, or a `rayon` pool that sends its result over a `oneshot` channel |
| a synchronous loop that runs until shutdown | a dedicated `std::thread` |

- A `spawn_blocking` closure cannot be cancelled once it starts. Bound the work inside it.
- Limit concurrent CPU jobs with a semaphore. The blocking pool grows to 512 threads by default.
- Password hashing is CPU work. It always belongs in `spawn_blocking`.

### Bound Everything

- Put a timeout on every wait for something outside the process: `tokio::time::timeout`, or the client's own setting.
- Use bounded channels. `mpsc::unbounded_channel` turns a slow consumer into memory growth.
- Decide what a full channel means: wait, reject, or drop. Write it down where you create the channel.
- Limit concurrency with `Semaphore`. Acquire the permit before you accept the work.

### Locks In Async Code

- Use `std::sync::Mutex` when no `.await` happens while you hold it. It is faster, and Clippy catches misuse.
- Use `tokio::sync::Mutex` only when the lock must span an `.await`. A refresh that one caller performs while others wait is a valid case. See `refresh` in [`auth.rs`](../reference/exampleservice/crates/service/src/auth.rs).
- Do not hold either kind across a call to a remote system on a request path. `refresh` is the one exception: the call has a short timeout, every waiter needs its result, and it runs in its own task so that no caller can abort it.

### Graceful Shutdown

The first SIGTERM or SIGINT cancels one `CancellationToken`. Everything else follows from it, in this order:

1. Readiness returns 503 on connections that are already open.
2. The listener closes. New connections are refused, including probes. Consumers stop receiving.
3. In-flight requests and messages finish.
4. Background tasks finish their current step.
5. The database pool closes. After a failed drain this step is skipped, because it would wait for the requests that still run.
6. Buffered spans are flushed.
7. The process exits.

Refused probes do no harm. The platform has already removed a terminating pod from its endpoints, and the `preStop` delay gives load balancers time to notice.

Steps 3 and 4 share one deadline, `SHUTDOWN_GRACE`. If it passes, the process exits with a failure and reports work in flight. Keep it longer than the longest request and shorter than the platform's grace period. See [../operations/deployment.md](../operations/deployment.md#graceful-shutdown-and-termination).

A second signal must end the process at once. Tokio keeps its signal handler installed after the first signal, so the default behavior does not return on its own. [`shutdown.rs`](../reference/exampleservice/crates/service/src/shutdown.rs) waits for the second signal and calls `process::exit`.

`axum::serve(...).with_graceful_shutdown(...)` waits for open connections with no time limit. Put a timeout around it.

### Async Function Signatures

- Spawned futures must be `Send + 'static`. Move owned values in and clone the `Arc` before the `async move` block.
- Accept async closures as `impl AsyncFn(...)`.
- Do not make a function `async` when it never awaits. Pedantic Clippy reports it.
- Avoid a `Stream` implementation by hand. Use `async` functions that return one item, or a channel.

## Common Mistakes And Forbidden Patterns

- `tokio::spawn` without a stored handle.
- `std::thread::sleep`, `std::fs`, or a blocking client inside an async function.
- `block_on` inside async code. It panics or deadlocks.
- A read-modify-write sequence with an `.await` in the middle and no transaction or lock.
- A `select!` loop that restarts a non-cancel-safe future in each iteration.
- A database pool closed before requests have drained.
- `sleep` used to wait for another task.

## Verification And Proof

- A test cancels the token and asserts that the loop returns. See `stopping_during_backoff_returns_the_event_to_the_queue` in [`consumer.rs`](../reference/exampleworker/crates/service/tests/it/consumer.rs).
- A test drops a request early and checks the result. See `abandoned_requests_are_still_counted` in [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs).
- A process test sends SIGTERM and checks the exit status.
- Time-dependent tests run with `#[tokio::test(start_paused = true)]`.

If you cannot say who owns a task and what stops it, the design is not finished.

## Where To Go Next

- Timeouts, retries, and load shedding: [../operations/resilience.md](../operations/resilience.md)
- Adding a loop: [../recipes/add-background-worker.md](../recipes/add-background-worker.md)
- Tokio's guide: [Graceful Shutdown](https://tokio.rs/tokio/topics/shutdown)
