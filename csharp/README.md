# C# Project Handbook

The engineering contract for C# services, workers, command-line tools and libraries. It makes many projects look and behave alike. It does not teach C#.

## Start Here

| You want to | Read |
|---|---|
| create a project | [checklists/new-project.md](checklists/new-project.md) |
| change something | [AGENTS.md](AGENTS.md). Its table names the pages for each change. |
| see finished code | [exampleservice](reference/exampleservice/README.md) (HTTP), [examplegrpc](reference/examplegrpc/README.md) (gRPC), [exampleworker](reference/exampleworker/README.md) (events) |
| decide what to build | [spec-intake.md](../platform/process/spec-intake.md) |
| choose a library | [framework-selection.md](decisions/framework-selection.md) |
| know why a rule exists | the page of the rule, or [maintainer-reference.md](maintainer-reference.md) |
| build several services as one product | [suite.md](../platform/suite.md) |
| take over a project, or work on an incident | [handoff.md](../platform/process/handoff.md), [incident-response.md](../platform/process/incident-response.md) |
| change this handbook | [CONTRIBUTING.md](CONTRIBUTING.md) |

An agent reads [AGENTS.md](AGENTS.md) first.

## Reading Paths

For a person who is new to the handbook. Read [project-setup.md](foundations/project-setup.md), [solution-and-project-design.md](foundations/solution-and-project-design.md) and [configuration.md](foundations/configuration.md) first. Then:

| Shape | Pages |
|---|---|
| HTTP service | [http-services.md](services/http-services.md), [security.md](operations/security.md), [database.md](services/database.md), [errors-and-logging.md](foundations/errors-and-logging.md), [add-http-endpoint.md](recipes/add-http-endpoint.md) |
| web application | the HTTP service, and [web-apps.md](services/web-apps.md) |
| gRPC service | [grpc-services.md](services/grpc-services.md), [security.md](operations/security.md), [errors-and-logging.md](foundations/errors-and-logging.md), [add-grpc-method.md](recipes/add-grpc-method.md) |
| event worker | [eventing-and-messaging.md](services/eventing-and-messaging.md), [database.md](services/database.md), [cancellation-and-async.md](foundations/cancellation-and-async.md), [add-event-consumer.md](recipes/add-event-consumer.md) |
| command-line tool | [style-and-review.md](foundations/style-and-review.md), [add-cli-command.md](recipes/add-cli-command.md) |
| library | [contracts-and-compatibility.md](foundations/contracts-and-compatibility.md), [style-and-review.md](foundations/style-and-review.md), [release-library-version.md](recipes/release-library-version.md) |

Every shape also needs [testing.md](quality/testing.md) and [linting.md](quality/linting.md). Every service needs [observability.md](operations/observability.md), [resilience.md](operations/resilience.md) and [deployment.md](operations/deployment.md).

## Map

| Folder | Contains |
|---|---|
| `foundations/` | code: structure, types, errors, configuration, time, asynchronous work, JSON, contracts, style |
| `services/` | HTTP, gRPC, web pages, events, database, cache |
| `operations/` | security, telemetry, resilience, deployment, CI and releases |
| `quality/` | tests and analysis |
| [recipes/](recipes/README.md) | the steps for one kind of change |
| [checklists/](checklists/README.md) | gates for a new project, a review, an upgrade and a release |
| [decisions/](decisions/README.md) | default libraries and the decisions behind them |
| [templates/](templates/README.md) | the files of a new project and the command that installs them |
| `reference/` | three compiled services with tests |
| [platform/](../platform/README.md) | what all languages share. It wins over this handbook. |

[glossary.md](glossary.md) explains the special terms.
