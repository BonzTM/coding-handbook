# Operability

Objectives, alerts, dashboards and runbooks for a service in production. [operations.md](../operations.md) owns the signals that they use.

## Default Approach

### Ownership

- The first section of `docs/runbook.md` identifies the service: purpose, repository, deployed units, owner, on-call rotation, escalation order, dependencies, data class, objectives, dashboards and alerts.
- An owner is a person or a rotation, not "the team".
- An operator can read the version, commit and image digest of the running service, and trace them to the release.

### Indicators

A service level indicator (SLI) is good events divided by valid events. Calculate it from the signals in [operations.md](../operations.md#metrics). If a signal is missing, fix the telemetry of the service. Do not add a signal only for the SLI.

| Shape | Indicator | Good events ÷ valid events |
|---|---|---|
| HTTP, gRPC | availability | responses without a server error ÷ valid requests |
| HTTP, gRPC | latency | requests faster than the threshold ÷ valid requests |
| worker | timeliness | work finished inside its deadline ÷ work due |
| worker | freshness | checks where the oldest waiting item is younger than the threshold ÷ all checks |
| CLI or library that you run as a product | success | successful operations ÷ attempted operations |

- A server error is an HTTP 5xx, or a gRPC status that [OpenTelemetry lists as a server error](https://opentelemetry.io/docs/specs/semconv/rpc/grpc/).
- A request that the service correctly rejects (4xx) is not a valid event. Leave it out of both numbers. List every other exclusion, for example planned maintenance, in the runbook. An exclusion never hides a server failure.
- Never use an average, a raw count or the state of a pod. An average hides the slow requests that users notice.
- One indicator measures one promise to users. State the promise in one sentence. A promise can also be a correct result or a completed job.

### Objectives

- Write an objective as `target over rolling window`, for example "99.9% of valid requests succeed over 30 days". Record it in the runbook with its owner, exclusions, point of measurement and data source. [Spec intake](spec-intake.md#compliance-and-objectives) has the start values.
- The error budget is `(1 - target) × valid events`. At 99.9% over 30 days, this equals about 43 minutes of full outage.
- When the budget is empty, stop risky changes and work on reliability until it recovers. The owner can write a different policy in the runbook.
- Never set 100%. It leaves no budget for any change.
- When you have measurements, set the target slightly below the measured result, if that is good enough for the users. Raise it later. Review it on a schedule.
- Give a critical journey its own objective when its promise differs. Do not create a series for each user or tenant.
- An objective of a dependency helps diagnosis. It does not replace the objective of the service.

### Alerts

| Channel | Use it for |
|---|---|
| page | the error budget burns fast, users are affected, and the responder can act now |
| ticket | slow burn, capacity trend, certificate near its end, deprecated or unreliable dependency |
| dashboard or log | everything else |

- Alert on the burn rate over a long and a short window together. This finds an outage and a slow decline, and ignores a short spike. Start with the values of the [SRE Workbook](https://sre.google/workbook/alerting-on-slos/). They are for a window of 30 days, so use 30 days for every objective.

  | Burn rate | Long and short window | Channel |
  |---|---|---|
  | 14.4 | 1 hour and 5 minutes | page |
  | 6 | 6 hours and 30 minutes | page |
  | 1 | 3 days and 6 hours | ticket |

- At low traffic, one failed request can page. Use a longer window or a synthetic request.
- Never page on CPU, garbage collection, a restart, a queue count, one failed probe or one error. Such an alert fires when users are fine, and stays silent when something new breaks. A page without user impact teaches the responder to ignore the next one.
- Open a ticket for a state that no request shows: dead letters, an outbox that gets old, a scheduled job that did not finish.
- Each alert names its severity, objective or risk, user impact, owner, dashboard, runbook section, first safe action and escalation.

### Dashboards

- Keep dashboards and alert rules as code in the repository. A change made only in the tool gets lost.
- Show first: indicators and budget burn, traffic, errors by class, latency distribution, saturation, and markers for releases and configuration changes.
- Then show dependencies, readiness, queue age, pool wait, retries, rejected load, memory and the signals in [Runtime Diagnosis](#runtime-diagnosis).
- Each panel answers a diagnostic question. Remove the others.
- Link from a panel to logs and traces for a single request. Do not add its ID as a metric attribute.
- A dashboard does not replace an alert or a runbook.
- Record the choice of monitoring and paging tools in an [ADR](decision-records.md).

### Runbook

Copy the template of the language to `docs/runbook.md`: [Go](../../golang/templates/runbook.md), [C#](../../csharp/templates/runbook.md), [Python](../../python/templates/runbook.md), [TypeScript](../../typescript/templates/runbook.md) or [Rust](../../rust/templates/runbook.md).

- Write the start values of the [rollout](rollout-readiness.md#start-values) and of an [incident](incident-response.md#start-values) into it.
- Cover each alert with impact, the access that the responder needs, diagnosis, mitigation, a check of the result, and escalation.
- Cover deploy, rollback, migration, scale limits, drain, replay of dead letters, secret rotation, restore, and communication in an incident.
- Change the runbook in the same pull request as the behavior. A release with a wrong runbook is not complete.
- Commands are ready to paste, bounded and read-only first. They never print a secret. A destructive step has a warning before it and follows the [approval rule](incident-response.md#stabilize).
- Keep the runbook readable when the service or its login is down.

### Capacity And Failure Modes

- Document the expected throughput, latency under load, queue, pool and memory limits, quotas of dependencies, scaling signal and behavior at saturation. Prove each number with a load test. Repeat it after a large change in traffic, payload, dependency or runtime.
- Cover these failures: dependency outage, expired credential or certificate, lost cache, growing queue, saturated database, lost telemetry, wrong configuration and bad release. Practice the ones with high risk.

### Runtime Diagnosis

Put these metrics on the dashboard, and use the tools after an alert. Do not page on them.

| Language | Look at |
|---|---|
| C# | `dotnet-counters` first: thread-pool queue, heap size, GC pause and exceptions. Then `dotnet-trace` for CPU and allocation, and `dotnet-dump` or `dotnet-gcdump` for leaks and deadlocks. The image has no shell, so prepare a debug container or a `dotnet monitor` sidecar with an authenticated endpoint before an incident, test it once and write it into the runbook. The tools need the [process namespace and the `/tmp` volume](https://learn.microsoft.com/en-us/dotnet/core/diagnostics/diagnostics-in-containers) of the service. See [observability](../../csharp/operations/observability.md) |
| Python | event-loop lag, owned tasks, work in progress, semaphore use, resident memory, file descriptors and out-of-memory restarts. Constant lag means a blocking call or saturation. A growing task count means lost ownership or missing backpressure. Watch memory in a soak test. Do not hide growth with restarts. Add GC data only when latency or CPU points to it. See [observability](../../python/operations/observability.md) |
| TypeScript | event-loop delay and memory. See [observability](../../typescript/operations/observability.md) |
| Rust | open connections and blocked runtime workers. See [observability](../../rust/operations/observability.md) |

## Verification And Proof

- Validate the alert rules in CI. Confirm that each page belongs to the burn rate of an objective.
- Cause a controlled failure. Confirm that the alert reaches the owner and names the correct runbook section.
- A person who did not write the service resolves that alert with the runbook alone. They find the version, roll back and confirm recovery. With one maintainer, an independent agent that has only the runbook and read access names the diagnosis and the commands. The maintainer runs them in a test environment.
- Call each contact in the escalation order. Confirm that it works. With one maintainer, the order can hold one contact.
- Compare each objective query with the population that the runbook documents.
- Practice a dependency outage, a bad release, a growing queue or a restore on a schedule.
