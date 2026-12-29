# Recipe: Add Scheduled Job

Use this for work that runs at an interval or at a calendar time.

## Choose

| Need | Use |
|---|---|
| a fixed interval, safe on every replica | [a polling worker](add-background-worker.md) |
| a calendar time, or exactly one run | a Kubernetes `CronJob` that runs a command of the same image |

## Files To Touch

- the use case or repository method that does one run
- a polling worker, or a command in `src/<app>/` plus a `CronJob` manifest
- tests

## Steps

1. Write one run as a function that takes its time window as an argument.
2. Make it idempotent for that window.
3. For a `CronJob`, set `concurrencyPolicy: Forbid`, `startingDeadlineSeconds`, `activeDeadlineSeconds` and `timeZone`. Copy the security context of [the migration Job](../templates/k8s-migrate-job.yaml).
4. Decide what happens to a missed run: skip it, or do it late.
5. Record the time of the last success as a metric, and alert on its age.

## Invariants To Preserve

- Two runs never overlap for one window.
- Every run has a deadline.
- The code reads time from the injected clock.

## Proof

```bash
uv run pytest tests/unit -k '<job>'
make test-integration
```

Run the same window twice and prove one effect.
