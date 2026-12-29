# Rollout Readiness

The gate between a verified artifact and production traffic. Use it for each rollout. [operations.md](../operations.md#release-evidence) owns the evidence for the artifact, and [suite.md](../suite.md#deploy-order) owns the order of several services.

## Default Approach

### Start Values

Copy these into the runbook. Tune them for the project.

| Value | Start |
|---|---|
| steps of the new version | one instance, then half, then all |
| steps of a flag | a small share of the calls, then all. A flag without shares goes on in one instance first |
| observation of each step | 30 minutes |
| final observation, with all traffic on the new version and the flag on | 24 hours, and one run of each scheduled job |
| abort | burn rate above 14.4 for 5 minutes, or wrong data |

### Before

Artifact and compatibility:

- [ ] The release gate is green for this exact artifact. Version, tag and digest agree.
- [ ] The artifact started, reported ready, ran as non-root, and drained on SIGTERM inside the [deadlines](../operations.md#deadlines).
- [ ] The schema change follows the [release steps](../operations.md#data). The migration runs as its own job and finishes before the new version takes traffic. The service never migrates at start. Recovery was practiced.
- [ ] [HTTP](../http-contract.md#versions-and-compatibility) and [event](../events.md#evolution) contracts are compatible, or the consumers know the break and its dates.
- [ ] New behavior is behind a flag that is off, with an owner and an end date. You can then undo the behavior without undoing the code. Leave out the flag only when the product makes no sense with it.

Plan:

- [ ] The runbook has the steps, the observation times and the abort limits. Add limits for latency or saturation when the change can affect them. Each has a number and a time window.
- [ ] The rollback plan names the previous digest, the exact command, the flag and configuration changes, and its owner. It says what a rollback cannot undo in data, messages, caches and external systems.
- [ ] A dry run of the rollback succeeded.

Signals:

- [ ] New behavior that users notice has an [indicator and an objective](operability.md#indicators).
- [ ] The dashboards for those indicators are open.
- [ ] [Burn-rate alerts](operability.md#alerts) cover the new behavior. A controlled failure reached the owner and the runbook.
- [ ] The error budget can absorb the risk. If it is empty, the owner of the objective approved the rollout.
- [ ] A load test covers throughput, slowest requests, queues, pools, memory and recovery from overload.
- [ ] The [runbook](operability.md#runbook) covers the new behavior and its alerts.

### During

1. Send traffic to one instance or a small share first. Never change all instances at once.
2. Confirm the version of the new instance in its logs, and the digest with `kubectl get pods -l app=<app> -o jsonpath='{.items[*].spec.containers[*].image}'`.
3. Let `/readyz` decide which instance gets traffic. Remove an instance that fails.
4. Run the old and new versions together until the step has proved that both work with the same schema and contracts.
5. Check that the connections of all old and new instances together stay inside the limit of the database and other dependencies.
6. Read the indicators on the dashboard. Increase the traffic only when they are healthy for the full observation time.
7. When all traffic is on the new version, turn the flag on in the steps above. Use the same observation time and abort limits. Without this, the observation tests only the old behavior.
8. If a limit is reached, stop and roll back, or turn the flag off. Do not discuss the limit during the rollout. Never run a down migration.

### After

1. Start the final observation when all traffic is on the new version and the flag is on.
2. Watch the burn rate, new error classes, latency, saturation, queues, memory and restarts.
3. Test one critical journey and the background work.
4. Close the rollout. Record the version and the change, and set the date to remove the flag. Or roll it back. Never leave it half done.
5. After a rollback, confirm that users and data have recovered. Tell the owner of the objective how much budget was used. File the fix, and [review the incident](incident-response.md#review) if users were affected.

## Verification And Proof

- Each box above has a link to its evidence.
- The first step was healthy on the dashboard before more traffic moved.
- The burn rate stayed inside the policy for the full observation time at full traffic.
