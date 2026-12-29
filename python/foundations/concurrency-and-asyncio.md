# Concurrency And Asyncio

Task ownership, limits and shutdown for asynchronous code.

## Default Approach

Use asyncio for concurrent I/O in services and workers. Keep a simple CLI synchronous. A library does not force asyncio on its callers, unless asynchronous I/O is its purpose. Concurrency does not repair a slow query or algorithm.

### Ownership

- Run sibling work in an `asyncio.TaskGroup`. Leaving the block waits for every child. One failure cancels the others and raises an `ExceptionGroup`.
- Every task has an owner: a request, a task group or the lifespan. If you must use `asyncio.create_task()`, keep the reference, because the event loop [keeps only a weak one](https://docs.python.org/3/library/asyncio-task.html#asyncio.create_task). Cancel the task at shutdown, await it, and look at its result.
- A long-lived loop runs until a stop event. It catches a failed pass, records it and goes on. One bad item or a fixed count must never end it.
- If the loop itself dies, fail `/livez`. Otherwise the pod stays alive and useless.

[`workers/polling.py`](../reference/exampleservice/src/exampleservice/workers/polling.py) is the pattern to copy.

### Deadlines And Cancellation

- Bound work with `asyncio.timeout()`. A retry uses what is left of the total. If the caller has a shorter limit, that limit wins.
- The time that a task waits for a semaphore is part of the total. Enter the timeout first.
- Clean up in `finally`. If you catch `CancelledError`, raise it again. `TaskGroup` and `asyncio.timeout()` use it themselves, and they misbehave when it disappears.
- `asyncio.shield()` needs a comment that names the owner and the outer limit. Shield only the smallest step, and still await it.

### Limits

- Bound fan-out with a semaphore, and pipelines with `asyncio.Queue(maxsize=...)`.
- Do not create one task for each input item. Start a fixed number of consumers.
- Make each limit a setting with a safe maximum, and measure how often it is reached.
- `Queue.shutdown()` ends consumers. A sentinel value for each consumer is not necessary.

### Blocking And CPU Work

- No blocking call runs on the event loop. Use an async client, or `asyncio.to_thread()` for a small unavoidable call.
- The interpreter waits for executor threads at exit. A call that can hang needs a daemon thread and a limit, as in `Telemetry.shutdown()`.
- CPU work needs a process pool or a separate worker. Threads do not make it parallel on the default build. The free-threaded build needs an ADR, because each compiled package must support it.

### Resources And Generators

- Open a client, a stream or a session with `async with`.
- When you stop an asynchronous generator early, wrap it in `contextlib.aclosing()`. Cleanup then runs now and in the same context.
- Never leave a response, a cursor or a generator for the garbage collector.

### Shared State

Prefer immutable values with one owner. Hold an `asyncio.Lock` only for a short step, or for the one refresh that all callers wait for. It does not protect against other threads or processes. To hand work to another task, use a queue.

### Shutdown

[Platform operations](../../platform/operations.md#deadlines) owns the order and the budgets.

| Step | Mechanism |
|---|---|
| readiness fails, workers take no new pass | `DrainingServer.shutdown()` sets `Lifecycle.draining` |
| the listener still accepts | uvicorn `timeout_lame_duck` |
| accepted requests finish, then late ones are cancelled | uvicorn `timeout_graceful_shutdown` |
| the worker finishes, or is cancelled when the in-flight budget ends | lifespan, with `_worker_budget()` |
| clients and pool close, telemetry flushes | lifespan, with `shutdown_close_seconds` |

WARNING: A second SIGINT stops at once. uvicorn abandons open requests and skips the lifespan shutdown, so workers, pools and telemetry do not close. It is for a person at a terminal. The platform sends SIGKILL when the grace period ends.

## Common Mistakes And Forbidden Patterns

- A task that nobody awaits.
- `except Exception` around an `await` without a decision for the failure.
- A timeout around "request the stop" and not around "wait for the end".
- `time.sleep()` in asynchronous code.
- A client or engine that closes before its users finish.
- A lock that is held during unrelated I/O.

## Verification And Proof

```bash
uv run pytest tests/unit/workers tests/unit/test_server.py
PYTHONASYNCIODEBUG=1 uv run pytest
```

Test a failed item, a hung item, a stop during work, a stop that runs out of time, and a full limit. A warning about a pending task or an unclosed resource is a failure.

Related: [time](time.md), [add background worker](../recipes/add-background-worker.md).
