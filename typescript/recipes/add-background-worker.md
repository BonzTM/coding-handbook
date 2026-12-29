# Recipe: Add Background Worker

Use this when a process owns long-running or queued work. Rules: [async and cancellation](../foundations/async-and-cancellation.md). For events, use [add-event-consumer.md](add-event-consumer.md).

## Files To Touch

- `src/core/<feature>-worker.ts` and its test; the adapter under `src/lib/` or `src/db/`
- `src/index.ts` for the start, readiness and shutdown
- configuration, telemetry and runbook

## Steps

1. Write down the owner, the input, the queue size, the concurrency and the overflow policy.
2. Write `run(signals)`. One signal stops the intake. The other cancels running work.
3. Classify the results: permanent, transient, cancelled and poison.
4. Make a repeated effect idempotent. Then enable retries.
5. Start the worker after its dependencies are ready. Add its intake and its drain to the [shutdown order](../foundations/async-and-cancellation.md#graceful-shutdown-and-drain).
6. Record the backlog, the oldest age, the duration, the result and the saturation.

```bash
npm test -- src/core/<feature>-worker.test.ts
npm run verify
```

## Invariants To Preserve

- Every batch, page, attempt, task and dependency call has a limit.
- No log contains a complete job.

## Proof

- Tests cover the highest concurrency, an early and a late abort, a full queue, exhausted attempts and a poison item.
- A smoke test proves the drain and the deadline. Memory stays bounded at full load.
- `npm run verify` is green.
