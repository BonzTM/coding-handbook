# Async And Cancellation

Ownership, cancellation, concurrency and shutdown of asynchronous work.

## Default Approach

Every asynchronous operation has an owner, a bound, a cancellation path and an observed outcome.

### AbortSignal

- Take `signal: AbortSignal` as a named option in every I/O call, long computation, retry loop, queue wait and worker entry point.
- Pass the caller's signal on. A new controller in each layer cuts the caller off.
- Call `signal.throwIfAborted()` before expensive synchronous work and between its chunks.
- If a dependency cannot be cancelled, stop waiting for it, bound its resources and document the limit.
- Keep the abort reason. Classify cancellation apart from a timeout and from a dependency failure. Never retry it.

### Deadlines

Combine the caller's signal with a timeout inside the outbound adapter:

```ts
const timeout = AbortSignal.timeout(config.dependencyTimeoutMs);
const signal = AbortSignal.any([requestSignal, timeout]);
const response = await fetch(url, { signal });
```

[fetch-json.ts](../reference/exampleservice/src/lib/http/fetch-json.ts) also bounds the response and refuses redirects.

- Take each timeout from the time that the caller has left. Nested timeouts must not exceed the top-level deadline.
- Put timeouts in configuration, telemetry and the runbook, not in a hidden constant.
- Prefer the platform helpers, because they release their timer. Clear a manual timer in `finally`.

### Promise Ownership

- Await, return or hand over every promise. Lint rejects a floating promise.
- `void promise` is not ownership. Use it only at an adapter boundary that attaches a rejection handler and gives the work to a named supervisor.
- An event handler that cannot return a promise passes its failure to the component or process that owns it.
- Use `Promise.all` only when the fan-out is already bounded and one failure may end the whole group.
- Use `Promise.allSettled` only for partial results. Classify every rejection.
- State for each group whether one failure cancels the siblings and which error returns.

### Lifetimes

- Child work ends before its request, job, component or process. The owner aborts it and awaits it before it reports completion.
- The process owns listeners, consumers, timers, pools, exporters and worker threads. No work starts on import.
- In React, use the signal of TanStack Query. For an effect, create the controller inside it and abort in the cleanup. An `isMounted` flag cancels nothing.

### Bounded Concurrency

WARNING: Never map an unbounded collection into `Promise.all`.

- Set a maximum input count and a concurrency limit. Use a fixed worker pool. A limiter library needs the [dependency review](../decisions/framework-selection.md).
- Give each queue a capacity and an overload policy: wait within a deadline, reject, shed or persist elsewhere.
- Put batch size, page count, retries and workers in configuration, with an upper bound.
- Stop a pagination loop at a page limit, because a dependency can return a broken cursor.

```ts
const MAX_BATCH = 1_000;
const MAX_WORKERS = 32;

export async function runBounded(
  tasks: readonly ((signal: AbortSignal) => Promise<void>)[],
  concurrency: number,
  signal: AbortSignal,
): Promise<void> {
  if (tasks.length > MAX_BATCH) throw new RangeError("batch too large");
  if (!(concurrency >= 1 && concurrency <= MAX_WORKERS)) {
    throw new RangeError("invalid concurrency");
  }
  const failure = new AbortController();
  const stop = AbortSignal.any([signal, failure.signal]);
  const queue = tasks.values();
  let finished = 0;
  const work = async (): Promise<void> => {
    for (const task of queue) {
      if (stop.aborted) return;
      try {
        await task(stop);
        finished += 1;
      } catch (error: unknown) {
        failure.abort(error);
      }
    }
  };
  await Promise.all(Array.from({ length: Math.floor(concurrency) }, work));
  // A cancellation that came after the last task finished changes nothing.
  if (finished < tasks.length) stop.throwIfAborted();
}
```

The workers share one iterator. The first failure cancels the siblings. The function returns after every task has ended.

### Process Failures

`uncaughtException` and `unhandledRejection` are fatal, because the process state is unknown. Record the event, stop within a bound and exit with a nonzero code. See [main.ts](../reference/exampleservice/src/main.ts).

### Graceful Shutdown And Drain

The [operations contract](../../platform/operations.md#deadlines) owns the order and the budgets. The composition root implements them:

1. Turn readiness off. Continue to accept requests for the drain delay.
2. Stop the listener, the consumers and the schedulers.
3. Wait for accepted work. **Do not abort its signal yet.**
4. When the in-flight budget ends, abort what remains.
5. Close pools and clients. Flush telemetry last.

WARNING: A shutdown that aborts first turns each deploy into failed requests. It can also report a failure for a write that committed.

- Copy [shutdown.ts](../reference/exampleservice/src/lib/lifecycle/shutdown.ts). It takes the steps as functions, so fake timers can test it.
- Use one signal for the process lifetime and another for accepted work. They end at different times.
- A second stop call returns the first promise.
- A fatal error skips the drain delay.
- When the budget ends, record what remains, without payloads. Exit nonzero when a resource did not close.
- Acknowledge a message only after its durable effect. Interrupted work stays eligible for redelivery.

### Event Loop

- Make no synchronous file, crypto, compression, parsing or child-process call on a request or consumer path.
- Split CPU work into bounded chunks, or move it to a worker thread.
- Measure event-loop delay where saturation is a risk. High delay means blocking work or missing capacity. A longer timeout only hides it.
- Bound recursive promises, `queueMicrotask`, `process.nextTick` and zero-delay timers, and check the signal. They starve timers and I/O.
- For streams, use `pipeline`, pass the signal and cap the buffered bytes. Never collect an unbounded stream in memory.

### Worker Threads

Use `worker_threads` only for measured CPU work that delays the event loop. They do not make I/O faster.

- Define a small message protocol and validate it on both sides.
- Cap the workers and the queued jobs. Transfer large buffers.
- Send no secret and no unbounded object.
- Handle a failed start, an invalid message, a nonzero exit, a timeout, cancellation and replacement. Await termination within a bound.
- State whether a crash fails or requeues its job.

### Child Processes

Prefer a library to a command. When a command is necessary:

- Pass an argument array without a shell. Fix the executable and the working directory.
- Pass a minimal environment and a signal. Bound the output and the time.
- Await the exit. Kill the process when it ignores the signal.

## Common Mistakes And Forbidden Patterns

- `.catch(() => undefined)`, or `void` to silence the linter.
- `new Promise(async ...)`, or an async array callback whose result is ignored.
- A retry after cancellation, a validation failure or a denied authorization, or of work that is not idempotent.
- Production polling without a bound and a backoff.
- A shutdown that aborts accepted work before its budget ends, or closes the database before that work finishes.

## Verification And Proof

Use controlled promises, fake clocks and local servers. Wait for the event that ends the work, never for a sleep. Cover:

- an aborted signal before the start and during the work, a timeout, and the release of resources
- a failed sibling and the partial-result policy
- the highest observed concurrency, and a full queue that keeps memory bounded
- a stop that drains, a second stop signal, and an expired drain budget
- a process failure that exits nonzero
- event-loop delay and queue depth under representative CPU load, where worker threads exist

Related: [time](time.md), [errors and logging](errors-and-logging.md), [resilience](../operations/resilience.md), and [deployment](../operations/deployment.md).
