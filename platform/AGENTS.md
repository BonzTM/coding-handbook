# AGENTS.md - Platform Contract

This section owns every rule that must be the same in all languages. A service in Go, a worker in Python, an API in C# and a frontend in TypeScript form one system only if they agree on these values.

## Purpose

- Use this section for values that cross a process boundary: HTTP bodies, tokens, events, logs, metrics, ports and deadlines.
- Use the language handbook for how to implement them.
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
| A shared value itself | [decisions/README.md](decisions/README.md) | every language handbook and reference that uses it, the fixtures | ADR recorded; `./verify all` passes |

## Enforcement

- [fixtures/](fixtures/README.md) holds one example of each shared shape.
- Each service and worker reference keeps an identical copy in a `platform-fixtures` directory and tests its own output against it.
- `./verify` fails when a copy differs from the original.
