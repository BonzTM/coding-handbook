# Go Project Handbook

One way to build Go services, workers, CLIs and libraries, with complete projects to copy.

## Start

| You want to | Go to |
|---|---|
| create a project | [checklists/new-project.md](checklists/new-project.md) |
| change a project | [AGENTS.md](AGENTS.md#change-routing) finds the right page |
| give the handbook to an agent | point it to [AGENTS.md](AGENTS.md) |
| change the handbook | [CONTRIBUTING.md](CONTRIBUTING.md) |

An agent reads `AGENTS.md` and then two or three pages for a task. It does not read the handbook from start to end.

## References

Each one is a complete project. Its gate runs in the CI of this repository.

| Reference | Shape |
|---|---|
| [exampleservice](reference/exampleservice/README.md) | HTTP and PostgreSQL |
| [examplegrpc](reference/examplegrpc/README.md) | gRPC |
| [exampleworker](reference/exampleworker/README.md) | NATS JetStream, PostgreSQL inbox and outbox |

## Default Stack

| Concern | Default |
|---|---|
| HTTP | `net/http`, OpenAPI |
| data | PostgreSQL, `pgx`, `sqlc`, `goose` |
| messages | CloudEvents, NATS JetStream |
| telemetry | `log/slog`, OpenTelemetry |
| identity | OpenID Connect tokens |
| image | distroless, static binary |
| gate | `make verify` |

[decisions/framework-selection.md](decisions/framework-selection.md) has every concern and the alternatives.

## Reading Paths

For a person who wants to learn the approach. Read the reference next to each page.

| Shape | Pages |
|---|---|
| all | [project-setup](foundations/project-setup.md), [package-design](foundations/package-design.md), [errors-and-logging](foundations/errors-and-logging.md), [testing](quality/testing.md) |
| HTTP | [http-services](services/http-services.md), [database](services/database.md), [identity-and-access](operations/identity-and-access.md) |
| web application | the HTTP pages, then [web-apps](services/web-apps.md) |
| gRPC | [grpc-services](services/grpc-services.md), [identity-and-access](operations/identity-and-access.md) |
| worker | [eventing-and-messaging](services/eventing-and-messaging.md), [database](services/database.md), [context-and-concurrency](foundations/context-and-concurrency.md) |
| CLI | [add-cli-command](recipes/add-cli-command.md), [configuration](foundations/configuration.md) |
| library | [contracts-and-compatibility](foundations/contracts-and-compatibility.md), [style-and-review](foundations/style-and-review.md), [release-library-version](recipes/release-library-version.md) |
| production | [observability](operations/observability.md), [deployment](operations/deployment.md), [resilience](operations/resilience.md), [operability](operations/operability.md) |

## Map

- `foundations/`: layout, types, errors, configuration, concurrency, time, JSON, contracts, Git
- `services/`: HTTP, HTML, gRPC, events, database, cache
- `operations/`: telemetry, identity, security, data, resilience, deployment, release, objectives
- `quality/`: tests and linting
- `recipes/`, `checklists/`, `decisions/`, `templates/`: each has an index
- [glossary.md](glossary.md), [maintainer-reference.md](maintainer-reference.md), [onboarding-and-handoff.md](onboarding-and-handoff.md)
- [../platform/](../platform/README.md): the contracts that all languages share
