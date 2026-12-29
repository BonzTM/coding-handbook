<!-- Installed as docs/runbook.md. Fill each <placeholder>, and delete what does not apply.
A person who has never seen the service must be able to act on an alert with this file alone.
Change it in the pull request that changes the deployment, an alert or a dependency. -->

# Runbook: <app>

- **Purpose:** <what it does and for whom>
- **Owner and escalation:** <who to call, in order>
- **Environments:** <name, address>
- **Dashboards, logs, traces:** <links>

## Objectives

| Indicator | Target | Window |
|---|---|---|
| requests without a 5xx | <99.9%> | 30 days |
| requests under <300 ms> | <99%> | 30 days |
| age of the oldest unsent event | <60 s> | 7 days |

When the error budget is spent: <what stops until it recovers>.

## Alerts

### <Alert name>

- **Meaning:** <what users see>
- **Check:** <the last deployment, the error class in the logs, the health of each dependency>
- **Act:** <the command or the section below>
- **Escalate:** <when and to whom>

## Operations

### Deploy

1. Run the migration job of the new digest and wait for it.
2. Apply the deployment with the same digest.
3. Confirm that `/readyz` returns 200 on each instance and that the error rate is stable.

### Roll Back

1. Apply the deployment with the previous digest: <where to find it>.
2. Do not run a down migration. The previous version works with the new schema.

### Scale

<Command and limits. The sum of all connection pools must stay below the server limit.>

### Send Dead Letters Again

1. Read the class and the reason of the messages in `dead_letters`.
2. Fix the cause.
3. Run `/app -redrive 100` in the image of the current release.

## Dependencies

| Dependency | When it fails | Action |
|---|---|---|
| PostgreSQL | `/readyz` returns 503 and requests fail | <action> |
| identity provider | known tokens still work; a new instance is not ready until it has the keys | <action> |
| telemetry collector | nothing for users; signals are missing | <action> |
| <other> | <symptom> | <action> |

## Recovery

- **Secrets:** <where they are, who can read them, how to rotate each one>
- **Backup:** <location, retention>. Last tested restore: <date and duration>.
- **Restore:** <steps>
- **Full loss:** <the order in which to start things>
