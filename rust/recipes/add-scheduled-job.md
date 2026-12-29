# Recipe: Add Scheduled Job

Use this when work runs at set times instead of in response to a request or event.

## Files To Touch

- `crates/service/src/config/` for a subcommand, or a module for a loop
- the use case in `core`
- `k8s/` for a `CronJob`, if you use one
- `crates/service/src/metrics.rs`

## Steps

1. Choose the trigger:

   | Schedule | Use |
   |---|---|
   | a time of day or a calendar rule | the platform's scheduler, which starts a subcommand of the same image |
   | every few seconds or minutes | a loop in the process; see [add-background-worker.md](add-background-worker.md) |

   Prefer the first. It keeps a history. A Kubernetes CronJob can [start a job twice or not at all](https://kubernetes.io/docs/concepts/workloads/controllers/cron-jobs/), so step 3 is not optional.

2. Write the job as a use case that takes the current instant. Compute the period from that value, so a late run processes the right data.
3. Make it safe to run twice. Store a key such as the report date, and write with `ON CONFLICT DO NOTHING`.
4. In a loop with several replicas, take a transaction-level advisory lock:

   ```rust
   let acquired: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
       .bind(REPORT_LOCK)
       .fetch_one(&mut *tx)
       .await?;
   ```

   Skip the run when another replica holds it. The lock ends with the transaction.
5. Limit the run time. Set `concurrencyPolicy: Forbid` and `activeDeadlineSeconds` on a `CronJob`.
6. Decide what happens to a missed run: skip it, or catch up. Write it down.
7. State the time zone.

## Invariants

- Two runs for the same period have the effect of one.
- The job reads the clock once.
- A failed run ends with a non-zero exit code or an error metric.

## Proof

- A test runs the job twice for one period and checks the result.
- A test with a fixed clock covers the first and last moment of a period.
- An alert fires when the last success is older than two periods.
- `make verify`
