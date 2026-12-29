# Maintainer Reference

Why the handbook has these rules. Read [AGENTS.md](AGENTS.md) first. Read this page when you want to change a rule.

## The Main Choices

| Choice | Reason |
|---|---|
| Standard library first | It is stable for years, and every Go developer knows it. Each dependency is code that you must update and trust. |
| One layout for all projects | A person or an agent that knows one project knows all of them. |
| `internal/core` without transport and storage | The rules can be tested without a server, and a second transport needs no copy of them. The linter enforces it, because review alone did not. |
| Ports in the consumer | The consumer states what it needs. The adapter can change. |
| SQL with `sqlc` | The query is visible, and the compiler checks the types. An ORM hides the query until it is slow. |
| One method for one transaction | Two methods that belong together can be called wrongly. Our earlier inbox had that defect: it lost a message after one transient failure. |
| Copied packages in place of a shared library | A shared library couples the releases of all services. |
| Secure defaults that stop the start | A warning in a log does not protect anyone. Our earlier reference started without authentication. |
| Tools in their own module | See [ADR 0001](decisions/0001-separate-tools-module.md). |

Values that several languages share have their reasons in the [platform records](../platform/decisions/README.md).

## How The Parts Fit

| Part | Role |
|---|---|
| [AGENTS.md](AGENTS.md) | rules and routing. An agent reads it for each task. |
| `foundations/`, `services/`, `operations/`, `quality/` | one page for each topic. It states the rule and how to prove it. |
| `recipes/` | the steps of one change |
| `checklists/` | the gate of one moment |
| `reference/` | the rules as code. It wins over a sample in the prose. |
| `templates/` | the files of a new project |

A rule has one home. The other pages link to it.

## Process Lifecycle

1. Select the mode.
2. Load and validate the settings.
3. Create the loggers and the telemetry.
4. Open the pool, the broker and the listeners.
5. Wire the use cases.
6. Serve until a signal or a failure.
7. Drain, stop, close, flush.

`cmd/<app>/main.go` shows steps 1 to 5. `internal/runtime` owns steps 6 and 7.

## Typical Failures

| Symptom | Cause | Fix |
|---|---|---|
| tests pass, and the deployment fails | nothing ran the image or the migration | run the compose stack in the pipeline |
| errors during each deployment | the listener closed before the traffic moved | the drain delay |
| requests hang and then all fail | a call without a deadline holds the pool | deadlines and `statement_timeout` |
| an event has no effect | the inbox record committed without the change | one transaction |
| the metrics store is slow | an attribute with many values | remove the attribute |
| a gate that never fails | the rule matches nothing | a negative fixture |

## Sources

- [Effective Go](https://go.dev/doc/effective_go), [Code Review Comments](https://go.dev/wiki/CodeReviewComments)
- [module layout](https://go.dev/doc/modules/layout), [release policy](https://go.dev/doc/devel/release)
- [OWASP cheat sheets](https://cheatsheetseries.owasp.org/)
- [Site Reliability Engineering](https://sre.google/books/)
