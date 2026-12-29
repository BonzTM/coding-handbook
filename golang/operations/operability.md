# Operability

Objectives, alerts and the runbook of a service.

## Default Approach

### Objectives

Measure what a user notices, as a share of good events in a window of 30 days.

| Service | Good event | Source |
|---|---|---|
| HTTP, gRPC | a request without a server error | `http.server.request.duration` by status |
| HTTP, gRPC | a request under the latency limit | the same histogram |
| worker | an event that is processed in time | age of the oldest open item |

- Choose the target from what users need and what the service does today. 99.9% allows 43 minutes of failure in 30 days.
- The error budget is the allowed failure. While budget is left, ship. When it is spent, work on reliability first. The owner decides this once, before it happens.
- Count a refusal of overload and a timeout as failures. Do not count a 4xx that the client caused.

### Alerts

- **Page a person only when users are affected and the person can act.** Everything else is a ticket or a dashboard.
- Alert on the speed at which the budget burns, in a long and a short window together:

  | Burn rate | Windows | Action |
  |---|---|---|
  | 14.4 times | 1 hour and 5 minutes | page |
  | 6 times | 6 hours and 30 minutes | page |
  | 1 times | 3 days and 6 hours | ticket |

  These values come from the [SRE Workbook](https://sre.google/workbook/alerting-on-slos/).
- With little traffic, one failure can page. Use a longer window, or a synthetic request.
- Also alert on states that no request shows: dead letters above zero, an outbox that grows old, a scheduled job that did not finish, a certificate that ends soon.

### Runbook

- `docs/runbook.md` starts from the [template](../templates/runbook.md). Each alert links to its section.
- A person who does not know the service can act with it. Test this with such a person.
- Change it in the pull request that changes the behavior.

### Dashboards

Keep them as files in the repository. The first one shows traffic, errors, latency and saturation, for each version.

## Common Mistakes And Forbidden Patterns

- A page for high CPU or a restart.
- A target of 100%.
- An average latency. It hides the slow requests.
- An alert without a runbook section.

## Verification And Proof

- Cause each alert once in a test environment: stop the database, add latency, send an invalid message.
- Follow the runbook from the page to the recovery.
