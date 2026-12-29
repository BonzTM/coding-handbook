# Incident Response

What the responder does after a page. You do not need this page to build or change code.

Restore the users first, with the action that is easiest to undo. Find the cause later. Use the service [runbook](operability.md#runbook).

## Default Approach

### Start Values

Copy these into the runbook. Tune them for the project.

| Value | Start |
|---|---|
| major incident | users cannot finish a critical journey, or data is lost or exposed |
| minor incident | everything else that users notice |
| acknowledge a page | 15 minutes |
| next update in a major incident | 30 minutes |
| observation after the recovery | 1 hour |
| review | within 5 working days |

### Assess

1. Acknowledge the page in time. You are the incident commander until you hand over explicitly. If you are stuck, escalate in the order of the runbook.
2. Declare the severity. If unsure, choose the higher one, because lowering it later is cheap.
3. Open a channel and a record. Write each action with its UTC time. Keep facts, hypotheses, decisions, actions and results apart.
4. State the impact in one sentence: who, which journey and how badly. Add the start time and the affected version, region and tenants.
5. Read the [indicator](operability.md#indicators) that failed and its burn rate.
6. If you suspect a security or privacy incident, use the private escalation path. Save the evidence before you redeploy or delete anything.
7. If the alert shows no harm to users or data, file a fix for the alert and stop here.
8. Record the running release, configuration and migration, and the last good state.

### Stabilize

> **Warning.** Do not edit production data, run an unplanned migration, or start a retry or replay without a limit. Before a destructive action, a second maintainer approves it. With one maintainer, write the action, its effect and the backup that you verified, then confirm it yourself. An agent never approves its own destructive action.

First list the recent changes: release, migration, flag, configuration, secret, dependency and platform.

| Situation | First action |
|---|---|
| started with a release | roll back to the previous digest, unless the schema, messages, caches, configuration or external effects prevent it |
| started with a flag | turn the flag off. This is faster than a deployment |
| started with a migration | follow the recovery steps of the runbook |
| too much load | add instances inside the limits of the runbook. Check the connection limit of the database first, because more instances can exhaust it |
| still too much load | reject load, pause intake, reduce concurrency or use the documented degraded mode |
| a dependency or region is down | use the documented fallback, or a failover that you have practiced |

- Change one thing at a time. Before each action, write what you do, the effect that you expect, who does it and how to undo it. Then confirm that the burn rate changes.
- Freeze other changes when the severity requires it.

### Diagnose

Start when users are stable. Use signals. Do not experiment on a stable service.

1. Compare the start time with the changes and the events of the platform.
2. Read the metrics: failed indicator, error class, slowest requests, saturation and the [runtime signals](operability.md#runtime-diagnosis).
3. Read the logs of the affected component in the incident window. Follow one `trace_id`. Do not copy personal data into the record.
4. Follow the trace to see whether the service or a dependency is slow or fails.
5. Check `/readyz`, the database, the broker, other dependencies, certificates and DNS.
6. Write one hypothesis that a signal can disprove. Test it before the next one.

### Communicate

- First message: impact, severity, owner and the time of the next update.
- Send updates at the fixed interval, also when nothing changed, because silence looks like nobody is working. Send one at once when the impact changes.
- Tell the groups that the severity requires: affected teams, support, status page and management.
- Outside the team, describe only the impact and what is confirmed. Leave out jargon, blame, guesses and internal details.
- Announce mitigation, recovery and the end of the incident as separate messages.

### Recover

1. Confirm that the indicator is back inside its objective and stays there for the observation time. A closed alert is not proof.
2. Confirm `/readyz`, one critical journey, workers, queues and dependencies at normal traffic.
3. Look for lost, partial and repeated writes. Compare counts, idempotency records, outbox, inbox, caches, indexes and dead letters.
4. Repair or replay only with a tool that repeats without harm, has a rate limit, a dry run, an audit record and a stop control.
5. File the permanent fix. Give each temporary flag, scale, access, route or debug setting an owner and an end date.
6. Let the alert clear by itself. Do not silence it.
7. Record the end time, impact, mitigation and remaining risk. Close the incident when each temporary change is removed or tracked.

### Review

- Write a blameless review in time. Include the timeline from detection to recovery, the measured impact, the contributing causes, and why each control worked or failed.
- Ask whether the page came in time, showed a symptom and had the necessary telemetry.
- File each action as an issue with one owner, a priority and a due date. Without an owner it is not an action. Prefer a test or an alert over a rule for people.
- Correct the runbook, alerts, dashboards, limits and tests now, not later.
- Share the review with the affected owners. Follow the actions until they are closed.

## Verification And Proof

The incident is finished when you can point to each of these:

- a UTC timeline with the commander, the impact, the mitigation and the moment when the burn rate responded
- recovery of the indicator and of `/readyz`, and a check for lost and repeated data
- a review with owned and dated actions
- merged corrections of the runbook, alerts and tests
