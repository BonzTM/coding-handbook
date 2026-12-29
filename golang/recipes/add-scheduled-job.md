# Recipe: Add Scheduled Job

Use this when work must run at a certain time. For a fixed interval on each instance, use [add-background-worker.md](add-background-worker.md).

## Files To Touch

- the package that owns the job
- `cmd/<app>/main.go`: a new mode, for example `-job=close-day`
- `internal/db/migrations/`: the table `job_runs`
- `k8s/`: a CronJob with the security context of the migration Job
- `docs/runbook.md`: how to run it by hand

## Steps

1. Write the job as a function of the scheduled time: `Run(ctx context.Context, scheduledAt time.Time) error`. It works on "the day before `scheduledAt`", not on "now".
2. Add a mode that runs it once and exits with a code. A Kubernetes CronJob starts the mode. Set `timeZone`, `concurrencyPolicy: Forbid`, `activeDeadlineSeconds` and `startingDeadlineSeconds`.
3. Claim the run before the work. A CronJob can start twice, and a person can start it too:

   ```sql
   CREATE TABLE job_runs (
       job          TEXT        NOT NULL,
       scheduled_at TIMESTAMPTZ NOT NULL,
       started_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
       finished_at  TIMESTAMPTZ,
       PRIMARY KEY (job, scheduled_at)
   );
   ```

   ```sql
   -- One row: run the job. No row: another instance has the run or finished it.
   INSERT INTO job_runs (job, scheduled_at) VALUES ($1, $2)
   ON CONFLICT (job, scheduled_at) DO UPDATE SET started_at = now()
   WHERE job_runs.finished_at IS NULL
     AND job_runs.started_at < now() - $3 * interval '1 second'
   RETURNING job;
   ```

   `$3` is the time limit of the job plus a margin. After it, another start takes over a run that crashed.

4. Set `finished_at` in the transaction of the last write.
5. Decide what happens to a missed run: catch up from the last finished one, or skip it. Write the decision in the runbook.

## Invariants

- **An advisory lock alone is not sufficient.** It ends with the transaction, so an instance that starts a little later gets it and runs the job again.
- The job can run twice after a crash. Each write must have the same result the second time.
- The job has a time limit.

## Proof

- An integration test claims one run from two connections. Exactly one gets it.
- An integration test claims a finished run and gets nothing, and claims a run that crashed and gets it after the limit.
- An alert fires when `max(finished_at)` is too old.
