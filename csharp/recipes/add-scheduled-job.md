# Recipe: Add Scheduled Job

Use this for work at a time: each hour, or on weekdays at 02:00. [time.md](../foundations/time.md) has the rules for clocks.

Think first about a Kubernetes `CronJob` that runs the image with an argument. It suits a rare job that needs many resources, and the service then needs no schedule. Use the steps below for a frequent, short job.

## Files To Touch

- the job in `src/Orders.Core/` or `src/Orders.Infrastructure/`: `RunOnceAsync(CancellationToken)`
- `<Name>JobService.cs`, a `BackgroundService`, and its registration
- an options class for the interval and the timeout
- `tests/`

## Steps

1. Write `RunOnceAsync` without any knowledge of the schedule.
2. Write the loop with a `PeriodicTimer` and the injected clock:

   ```csharp
   using var timer = new PeriodicTimer(_interval, time);
   while (await timer.WaitForNextTickAsync(stoppingToken))
   {
       await RunBoundedAsync(stoppingToken); // catches, logs and counts a failure
   }
   ```

   For a calendar time, calculate the next one with an IANA zone, and wait with `Task.Delay(wait, time, stoppingToken)`. Decide what happens at 02:30 on the two days of the clock change. Quartz or Hangfire needs an ADR.
3. Give each run a timeout from the options. A run that hangs would otherwise stop the schedule.
4. Let one replica run. Take a lock for the run, in its transaction:

   ```csharp
   bool isLeader = await db.Database
       .SqlQuery<bool>($"""SELECT pg_try_advisory_xact_lock(hashtextextended('nightly-report', 0)) AS "Value" """)
       .SingleAsync(cancellationToken);
   ```

   The lock prevents only two runs at the same time. Each replica started at another moment, so its timer ticks at another moment too, and the lock can be free again. Step 5 decides whether the run is already done.
5. Make a run safe to repeat. Give it an identity such as the date, and store what is done under it in the same transaction. A replica that finds the identity skips the run.
6. Decide what a missed run means, and write it down: run at the next start, or wait for the next time. For "run at the start", read the time of the last success from the database.
7. Count runs by outcome (`success`, `error`, `skipped`), measure the duration, and record the time of the last success. Alert when that time is too old. A job that never runs reports no error.

## Invariants To Preserve

- A run never overlaps itself. The loop awaits it, and the timer keeps at most one missed tick.
- The effect of one logical run happens once, over all replicas and restarts.
- A failed run does not end the loop.
- Every clock is the injected one.

## Proof

- With `FakeTimeProvider`: one step of the interval gives one run. A run that takes longer than the interval gives no parallel run.
- A failing run: the next one still starts.
- On PostgreSQL: two runs at the same time have one effect. The same run repeated has one effect.
- A stop test, as in [add-background-worker.md](add-background-worker.md#proof).
- `pwsh ./verify.ps1`, and `-Integration` for the lock
