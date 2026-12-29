# TypeScript Project Handbook

The default engineering contract for TypeScript: Node.js services, workers, CLIs, libraries and React applications.

## Start Here

- **New project:** [spec intake](../platform/process/spec-intake.md), then [the new-project checklist](checklists/new-project.md). It generates a working repository.
- **Change in a project:** route it in [AGENTS.md](AGENTS.md), then follow the [recipe](recipes/README.md).
- **New dependency:** [framework selection](decisions/framework-selection.md). It also holds the default stack.
- **Contract between services:** [platform/AGENTS.md](../platform/AGENTS.md). It wins over this handbook.

The rules that never bend are the [repo-wide invariants](AGENTS.md#repo-wide-invariants).

## Reading Paths

Read [linting](quality/linting.md), [data modeling](foundations/data-modeling.md), [serialization](foundations/serialization.md) and [time](foundations/time.md) for every shape. A networked process also needs [resilience](operations/resilience.md), [deployment](operations/deployment.md) and [operability](../platform/process/operability.md).

| Shape | Read in this order | Example |
|---|---|---|
| HTTP service | [project setup](foundations/project-setup.md), [module design](foundations/module-design.md), [configuration](foundations/configuration.md), [HTTP services](services/http-services.md), [database](services/database.md), [security](operations/security.md), [observability](operations/observability.md), [testing](quality/testing.md) | [exampleservice](reference/exampleservice/) |
| React application | [project setup](foundations/project-setup.md), [type system](foundations/type-system.md), [React applications](services/react-applications.md), [data and state](services/frontend-data-and-state.md), [security](operations/security.md), [testing](quality/testing.md) | [examplefrontend](reference/examplefrontend/) |
| Full-stack feature | both paths above, [contracts](foundations/contracts-and-compatibility.md) | both |
| Background worker | [project setup](foundations/project-setup.md), [async and cancellation](foundations/async-and-cancellation.md), [configuration](foundations/configuration.md), [observability](operations/observability.md), [the recipe](recipes/add-background-worker.md) | [exampleworker](reference/exampleworker/) |
| Event-driven service | [contracts](foundations/contracts-and-compatibility.md), [eventing](services/eventing-and-messaging.md), [database](services/database.md), [testing](quality/testing.md) | [exampleworker](reference/exampleworker/) |
| CLI | [project setup](foundations/project-setup.md), [style](foundations/style-and-review.md), [configuration](foundations/configuration.md), [the recipe](recipes/add-cli-command.md) | none |
| Library | [project setup](foundations/project-setup.md), [module design](foundations/module-design.md), [contracts](foundations/contracts-and-compatibility.md), [style](foundations/style-and-review.md), [testing](quality/testing.md), [the release recipe](recipes/release-library-version.md) | none |

## Handbook Map

| Path | Content |
|---|---|
| [AGENTS.md](AGENTS.md) | contract, routing and verification |
| [maintainer-reference.md](maintainer-reference.md) | architecture, lifecycle and troubleshooting |
| `foundations/`, `quality/`, `services/`, `operations/` | rules for one topic |
| [recipes](recipes/README.md), [checklists](checklists/README.md) | procedures and gates |
| [templates](templates/README.md) | files and the project generator; the home of every exact version |
| [decisions](decisions/README.md) | the default stack and the ADRs |
| `reference/` | three packages that pass the gate |
| [glossary](glossary.md), [onboarding and handoff](../platform/process/handoff.md), [contributing](CONTRIBUTING.md) | words, ownership, and changes to this handbook |
