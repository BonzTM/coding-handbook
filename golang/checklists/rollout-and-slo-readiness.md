# Rollout And SLO Readiness Checklist

From a released digest to stable traffic.

## Ready

- [ ] The [release checklist](release.md) is complete for this digest.
- [ ] The dashboards show the error rate and the latency of this service, for each version.
- [ ] An alert exists for each objective. Its runbook section is current. See [operability.md](../operations/operability.md).
- [ ] The error budget allows the risk.
- [ ] The condition that stops the rollout is written down, for example "more than 1% of requests with a 5xx for five minutes".

## Roll Out

- [ ] The migration Job of the new digest completed.
- [ ] One instance runs the new version first. Its error rate and latency equal those of the old version.
- [ ] The remaining instances follow. `maxUnavailable` is 0.
- [ ] For a risky change, the code is behind a setting that is off, and the setting changes later.

## Roll Back

- [ ] When the stop condition is true, apply the previous digest at once. Look for the cause after that.
- [ ] Do not run a down migration.

## Verification

- [ ] The objectives are stable for one hour with full traffic, or for one full cycle of a scheduled job.
- [ ] The dead-letter count and the outbox age are normal.
- [ ] The changelog or the deployment log has the time and the digest.
