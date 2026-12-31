# AGENTS.md - Platform Contract

This section owns every rule that must be the same in all languages. A service in Go, a worker in Python, an API in C# and a frontend in TypeScript form one system only if they agree on these values.

## Purpose

- Use this section for values that cross a process boundary: HTTP bodies, tokens, events, logs, metrics, ports and deadlines.
- Use the language handbook for how to implement them.
- Use `process/` for how to plan, change, release and operate a project. These pages replace the copies in the language handbooks.
- If a language handbook and this section disagree on a shared value, this section wins. Fix the language handbook in the same change.

## Reading Rule

Read only the document that your row names. Each document stands alone.

## Change Routing

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| HTTP request, response, error, pagination, idempotency or header | [http-contract.md](http-contract.md) | OpenAPI document, generated clients, `fixtures/problem.json`, `fixtures/page.json` | conformance test against the fixtures passes |
| Event published or consumed | [events.md](events.md) | event schema, consumer tests, `fixtures/event.json` | the consumer accepts the fixture plus one unknown field |
| Login, token validation, roles, tenancy, service-to-service call | [security.md](security.md) | audit events, deny tests, deployment settings | production start without authentication fails; deny tests pass |
| Log field, metric, trace, probe, port, deadline, config key name | [operations.md](operations.md) | dashboards, alerts, deployment manifest | log line matches `fixtures/log-record.json`; shutdown budget adds up |
| Second service, shared contract, gateway, suite layout, end-to-end test | [suite.md](suite.md) | root compose file, `contracts/`, CI path filters | the whole suite starts with one command |
| New project, or a product decision that the specification leaves open | [process/spec-intake.md](process/spec-intake.md) | assumptions in the README, `decisions/` | every question has an answer; assumptions are listed |
| Feature or fix in an existing project: whether it needs a spec, acceptance criteria | [process/change-spec.md](process/change-spec.md) | `specs/` or the issue, the tests | each criterion has a check that failed without the change |
| Proof for a change, a verify skill, a review by an agent | [process/agent-verification.md](process/agent-verification.md) | the runtime driver, `.agents/skills/verify/`, the pull request | the driver was red for each rule that it protects |
| Bring the spec and proof parts into a new or existing project | [process/adoption.md](process/adoption.md) | the project files that the page names | the proof check was red once, and the driver was red for each rule |
| Personal, confidential or secret data in a field, export or log | [process/data-handling.md](process/data-handling.md) | data inventory, deletion and export code | fake personal data does not reach telemetry |
| Objective, alert, dashboard, runbook or production rollout | [process/operability.md](process/operability.md), [process/rollout-readiness.md](process/rollout-readiness.md) | `docs/runbook.md`, alert rules | a test alert leads to the correct runbook section |
| Branch, commit, pull request or ADR | [process/git-workflow.md](process/git-workflow.md), [process/decision-records.md](process/decision-records.md) | changelog, `decisions/` | gate green; branch rule met |
| Incident or change of owner | [process/incident-response.md](process/incident-response.md), [process/handoff.md](process/handoff.md) | runbook, issues | the proof list of the page is complete |
| A shared value itself | [decisions/README.md](decisions/README.md) | every language handbook and reference that uses it, the fixtures | ADR recorded; `./verify all` passes |

## Enforcement

- [fixtures/](fixtures/README.md) holds one example of each shared shape.
- Each service and worker reference keeps an identical copy in a `platform-fixtures` directory and tests its own output against it.
- `./verify` fails when a copy differs from the original.
