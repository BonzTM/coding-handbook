<!-- Copy to docs/runbook.md. Replace every <placeholder>; every production alert needs a procedure. -->

# Runbook: <service-name>

<one-line purpose and consumers.>

## Overview And Owners

- **Shape:** <service | worker | CLI | library>
- **Repo:** <repo-url>
- **Owner/on-call:** <team, rotation, links>
- **Escalation:** <ordered escalation path>
- **Environments:** <names, regions, URLs>
- **Entrypoint:** `src/<app>/__main__.py` — <surface>

## SLOs And Dashboards

| SLI | SLO / window | Error budget | Owner |
|---|---|---|---|
| availability | <target / 30 days> | <budget> | <owner> |
| latency | <target / 30 days> | <budget> | <owner> |
| <freshness/lag> | <target / 30 days> | <budget> | <owner> |

- **Budget exhaustion policy:** <action>.
- **Dashboards/logs/traces:** <links and repository definitions>.

## On-Call And Escalation

1. First responder: <rotation/contact>.
2. Escalate after <condition> to <owner>.
3. Declare an incident at <impact/threshold>; process: [incident response](<HANDBOOK_URL>/../platform/process/incident-response.md).

Acknowledge a page in <15 minutes>. Observe for <one hour> after a fix. Write the review in <five working days>.

## Common Alerts: Diagnosis And Remediation

### Alert: <symptom and burn rate>

- **User impact:** <impact>.
- **Diagnose:** check <dashboard>, recent releases, saturation, and dependency health.
- **Remediate:** <rollback, degrade, scale, or dependency procedure>.
- **Escalate if:** <condition/time>.

### Alert: <worker lag or readiness failure>

- **Diagnose:** <queue/DB/upstream/log/trace steps>.
- **Remediate:** <bounded replay, poison handling, scale, or rollback>.

## Key Operations

### Deploy

```bash
<deploy command or pipeline trigger>
```

Order: migration Job, wait for success, Deployment, smoke checks. Deploy by digest.

- Steps: <one instance for 30 minutes, then half, then all>. Observe for <24 hours>.
- Roll back when the burn rate is above <14.4 for 5 minutes> or data is wrong.

### Rollback

```bash
<redeploy previous digest or disable feature command>
```

Migration caveat: <forward-only/expand-contract recovery>.

### Scale And Drain

```bash
<scale command>
<drain or rollout command>
```

Limit: `maxReplicas` x (`DATABASE_POOL_SIZE` + 1) must stay below the PostgreSQL connection limit. Shutdown takes at most 25 seconds.

## Dependencies And Failure Modes

| Dependency | Purpose | Failure symptom | Mitigation |
|---|---|---|---|
| <PostgreSQL> | <state> | <symptom> | <timeout/degrade/restore> |
| <upstream> | <capability> | <symptom> | <bounded retry/fallback> |
| <broker> | <work> | <symptom> | <DLQ/replay> |

## Configuration And Secrets

- Settings: the table in the project README. Invalid values stop the start and name the key.
- Runtime config/secret store and access: <locations and owners>.
- Rotation: <per-secret procedure without exposing values>.

## Recovery Procedures

- **Startup failure:** <settings, secret, bind, migration diagnosis>.
- **Bad data/write:** <backup restore, RPO/RTO, validation>.
- **Poison/stuck work:** <identify, quarantine, replay>.
- **Full outage:** <cold-start order and dependency prerequisites>.
- **Backups:** <location, retention, last restore proof>.
