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
| requests under <250 ms> | <99%> | 30 days |
| age of the oldest unsent event | <60 s> | 30 days |

When the error budget is spent: <what stops until it recovers>.

Acknowledge a page in <15 minutes>. Observe for <one hour> after a fix. Write the review in <five working days>.

## Alerts

### Requests Fail (page)

- **Fires when:** the error budget burns 14 times too fast for one hour.
- **Meaning:** <what users see>
- **Check:** 1. the time of the last deployment, 2. the `error_type` of the failed requests, 3. `/readyz` and each dependency.
- **Act:** [roll back](#roll-back) if it began with a deployment. For a dependency, see [the table](#dependencies). For `overloaded`, [scale](#scale).
- **Escalate:** <after 30 minutes, to whom>

### Requests Are Slow (ticket)

- **Fires when:** the latency budget burns faster than planned for three days.
- **Check:** 1. the wait time of the database pool, 2. the slowest spans, 3. the duration of each dependency.
- **Act:** <fix the query, or scale within the limits>

### Messages Wait (page)

- **Fires when:** the oldest message or the outbox is older than <60 s>, or the consumer is paused.
- **Check:** 1. `catalog.consumer.paused`: the database does not answer. 2. The outcome of the processed messages. 3. A long attempt on one subject.
- **Act:** restore the database. The worker continues by itself, and no message is lost. For load, [scale](#scale).

### Dead Letters (ticket)

- **Act:** [send dead letters again](#send-dead-letters-again) after you fixed the cause.

## Operations

### Deploy

1. Run the migration job of the new digest and wait for it.
2. Apply the deployment with the same digest: <one instance for 30 minutes, then half, then all>. Observe for <24 hours>.
3. Confirm that `/readyz` returns 200 on each instance and that the error rate is stable. [Roll back](#roll-back) when the burn rate is above <14.4 for 5 minutes> or data is wrong.

### Roll Back

1. Apply the deployment with the previous digest: <where to find it>.
2. Do not run a down migration. The previous version works with the new schema.

### Scale

<Command and limits. The sum of all connection pools must stay below the server limit.>

### Send Dead Letters Again

1. Read the class and the reason of the messages in `dead_letters`.
2. Fix the cause.
3. Run `/app -redrive 100` in the image of the current release.
4. If the exit code is not 0, read the log of the command:
   - `the broker refuses a dead letter; it stays`: the others are sent. The record names the message with `event_id` and `dead_letter`, its position in the table. Correct the cause in `error_message`, for example the size limit of the broker, and run the command again.
   - No such record: the broker or the database does not answer. Restore it and run the command again. No message is lost.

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
