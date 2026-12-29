# Recipe: Add Scheduled Job

Use this when work runs later or repeatedly. Rules: [timers and schedules](../foundations/time.md#timers-and-schedules). Copy [repeat.ts](../reference/exampleservice/src/lib/lifecycle/repeat.ts). It runs the purge and the key refresh of the service.

## Files To Touch

- `src/core/<name>-job.ts` and its test; the scheduler in `src/lib/`
- `src/index.ts` for the start and the shutdown
- a table for the schedule, when it must survive a restart
- configuration, telemetry and runbook

## Steps

1. Define the schedule, the IANA zone, and what happens after a missed run, an overlap, a duplicate and a restart.
2. Keep the calendar calculation apart from the work. Inject the clock. Use a timer only in the scheduler.
3. Persist the intent when it must not get lost.
4. Bound the runs, the batch, the concurrency, the retries and the time.
5. Prevent an overlap, or make the work idempotent. With more than one replica, take an advisory lock.
6. Pass the signal of the process to the job, and check it between batches. On shutdown, clear the timer and wait for the current run. A job that ignores the signal uses up the close budget, and then the pool and telemetry do not close.
7. Record the result, the duration and the missed runs.
8. Write the manual start, the diagnosis and the replay in the runbook.

```bash
npm test -- src/core/<name>-job.test.ts
npm run verify
```

## Invariants To Preserve

- A missed or duplicate run never repeats a durable effect.
- A local rule names its zone and its daylight-saving policy.

## Proof

- Tests use the fake clock or fake timers. They cover the exact time, a missed run, an overlap, a duplicate and a restart, and daylight-saving gaps and folds when a local rule exists.
- A test stops the job between two batches. No handle stays open.
- `npm run verify` is green.
