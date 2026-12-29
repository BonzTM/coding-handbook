# AGENTS.md - C# Project Contract

The rules that hold in every C# repository, and the page that each change needs. A more detailed page can refine a rule here. It cannot weaken it.

## Fast Path

1. For a new build, finish [spec-intake.md](../platform/process/spec-intake.md). It says which decisions come from the specification, which to ask about, and which have a default.
2. Find your change in [Change Routing](#change-routing). Read the pages of that row. Do not guess where code belongs.
3. Use the defaults of the handbook, unless the repository documents an exception.
4. Keep the structure that the repository has, unless the task is to change it. Make small changes that a reviewer can follow, and no general cleanup.
5. Prove the change with the narrowest test first. Then run `pwsh ./verify.ps1`.
6. When a check fails, repair it or report it. Never call the change done before that.

[maintainer-reference.md](maintainer-reference.md) has the architecture and the reasons. The indexes list every [recipe](recipes/README.md), [checklist](checklists/README.md) and [decision](decisions/README.md). `reference/` holds compiled examples: [exampleservice](reference/exampleservice/README.md) (HTTP and PostgreSQL), [examplegrpc](reference/examplegrpc/README.md) (gRPC) and [exampleworker](reference/exampleworker/README.md) (events). Copy their code instead of inventing a structure.

## Repo-Wide Invariants

- **Shared contracts**: [platform/](../platform/AGENTS.md) owns the HTTP format, events, tokens, logs, ports and deadlines. It wins over this handbook.
- **One solution**: one `.slnx` at the root, with the SDK pinned by `global.json`. A second solution needs an architecture review.
- **Three projects**: `src/` and `tests/`. A service is `<App>.Api` (host), `<App>.Core` (domain) and `<App>.Infrastructure` (EF Core, clients). Fewer projects need a note in the README. More need a review.
- **Boundaries by reference**: Core references no other project, no ASP.NET Core and no EF Core. Api and Infrastructure reference Core. Only `Program.cs` uses Infrastructure from Api. `InternalsVisibleTo` names the matching test project only.
- **Thin Program.cs**: it wires configuration, services, telemetry, endpoints and shutdown. It holds no business rule.
- **Cancellation**: a `CancellationToken` goes through every asynchronous call. No `.Result`, `.Wait()` or `GetAwaiter().GetResult()` on work that is not complete. Every task has an owner.
- **Nullable**: on for the complete solution. Never turn it off in new code.
- **Secure start**: authentication is on by default. The process does not start without it outside Development and Test.
- **Errors**: exceptions for exceptional states. One RFC 9457 format for every failure. Log once, at the boundary that can act.
- **Logging**: `ILogger<T>` and `[LoggerMessage]` with a fixed message and typed parameters. No static logger.
- **Persistence**: EF Core, one `DbContext` for each service. Only `--migrate` changes the schema.
- **Testing**: every behavior change has a test. A database or an external boundary has an integration test with the real dependency, not only a fake.
- **Observability**: new network behavior has logs, metrics and a readiness story.
- **Cross-platform**: `verify.ps1` passes on Linux, Windows and macOS. PowerShell 7 is the only script runtime of the gate.
- **Dependencies**: the platform libraries first. Give a reason for every other package. Versions live in `Directory.Packages.props` with committed lock files.

## Change Routing

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| New repository | [checklists/new-project.md](checklists/new-project.md), [templates/README.md](templates/README.md) | the placeholders that `new-project.ps1` lists | the command ends with `verify: OK`; both probes answer in a container |
| Scope and acceptance before a build | [spec-intake.md](../platform/process/spec-intake.md) | acceptance criteria, defaults that you assumed | every open question is answered, asked or disclosed |
| SDK, repository layout, solution | [foundations/project-setup.md](foundations/project-setup.md) | `global.json`, `Directory.Build.props`, `Dockerfile` | locked restore, gate |
| HTTP endpoint, request or response | [services/http-services.md](services/http-services.md), [recipes/add-http-endpoint.md](recipes/add-http-endpoint.md) | `Contracts/`, `api/openapi.json`, `ProblemKinds` | endpoint tests, OpenAPI diff |
| HTTP middleware | [services/http-services.md](services/http-services.md), [recipes/add-http-middleware.md](recipes/add-http-middleware.md) | `Program.cs` | tests for a success, a rejection and an unmatched route |
| Idempotent write | [recipes/add-idempotent-write.md](recipes/add-idempotent-write.md) | migration, retention job | parallel duplicates and a lost commit |
| JSON shape, converters, unknown members | [foundations/serialization.md](foundations/serialization.md) | JSON context, golden files | golden diff, rejected inputs |
| Contract compatibility, versions, removal | [foundations/contracts-and-compatibility.md](foundations/contracts-and-compatibility.md), [recipes/deprecate-and-remove-contract.md](recipes/deprecate-and-remove-contract.md) | clients, changelog | compatibility check, usage at zero before a removal |
| gRPC method or proto file | [services/grpc-services.md](services/grpc-services.md), [recipes/add-grpc-method.md](recipes/add-grpc-method.md) | `api/`, error mapping | a deny test for the call type, `grpcurl` |
| Event consumer or publisher | [services/eventing-and-messaging.md](services/eventing-and-messaging.md), [recipes/add-event-consumer.md](recipes/add-event-consumer.md), [recipes/add-event-publisher.md](recipes/add-event-publisher.md) | `contracts/events/`, inbox and outbox, runbook | duplicate, outage and redelivery tests |
| Razor Pages, sessions, antiforgery | [services/web-apps.md](services/web-apps.md) | security headers, cookie settings | antiforgery and cookie tests |
| Business rule | [foundations/solution-and-project-design.md](foundations/solution-and-project-design.md) | the adapters, if a contract changed | unit tests in Core |
| Domain type, enum, typed ID | [foundations/data-modeling.md](foundations/data-modeling.md) | wire type, database mapping | construction and round-trip tests |
| Exceptions, results, log placement | [foundations/errors-and-logging.md](foundations/errors-and-logging.md) | `ProblemExceptionHandler` | error tests, one log record for each failure |
| Query, schema, transaction | [services/database.md](services/database.md), [recipes/add-database-feature.md](recipes/add-database-feature.md) | entity configuration, repository | integration tests on PostgreSQL |
| Migration | [recipes/add-migration.md](recipes/add-migration.md) | rollout plan | the migration applies; no pending model change |
| Configuration key | [foundations/configuration.md](foundations/configuration.md), [recipes/add-config-key.md](recipes/add-config-key.md) | `appsettings.json`, README table | start fails without a required value |
| Feature flag | [foundations/configuration.md](foundations/configuration.md) | default state, removal date | tests for both states |
| Background worker | [foundations/cancellation-and-async.md](foundations/cancellation-and-async.md), [recipes/add-background-worker.md](recipes/add-background-worker.md) | registration, readiness | a stop test: the item in progress finishes and no other starts |
| Scheduled job | [recipes/add-scheduled-job.md](recipes/add-scheduled-job.md), [foundations/time.md](foundations/time.md) | overlap rule, catch-up rule | tests with `FakeTimeProvider` |
| Tokens, tasks, channels, parallel work | [foundations/cancellation-and-async.md](foundations/cancellation-and-async.md) | callers without a token | deterministic tests without sleeps |
| Clocks, timeouts, time zones | [foundations/time.md](foundations/time.md) | injected `TimeProvider` | tests with `FakeTimeProvider` |
| Paths, line endings, culture, scripts | [foundations/cross-platform.md](foundations/cross-platform.md) | `.gitattributes`, `.editorconfig` | CI on three systems |
| Outbound client | [recipes/add-external-client.md](recipes/add-external-client.md), [operations/resilience.md](operations/resilience.md) | port in Core, telemetry | tests with a stub handler, timeout test |
| Cache | [services/caching.md](services/caching.md) | invalidation, metrics | tests for a stale read and a stampede |
| Logs, metrics, traces, probes | [operations/observability.md](operations/observability.md), [recipes/add-metric.md](recipes/add-metric.md) | dashboards, alerts | log fixture, metric test |
| Authentication, authorization, input, secrets, audit | [operations/security.md](operations/security.md), [checklists/security-review.md](checklists/security-review.md) | policies, audit records | a test for each rejection |
| Personal data, retention, deletion | [data-handling.md](../platform/process/data-handling.md) | redaction, retention jobs | export and deletion tests |
| CI, release, dependency automation | [operations/ci-and-release.md](operations/ci-and-release.md) | workflows, changelog | CI on three systems, a test tag |
| Library version | [recipes/release-library-version.md](recipes/release-library-version.md) | changelog, validation baseline | package validation |
| Service release | [checklists/release.md](checklists/release.md) | changelog | `gh attestation verify` |
| Container, limits, rollout | [operations/deployment.md](operations/deployment.md) | `Dockerfile`, manifests | the image starts; both probes answer |
| SLOs, alerts, runbook | [operability.md](../platform/process/operability.md), [templates/runbook.md](templates/runbook.md) | dashboards, error budget | each page alert has a runbook entry |
| New dependency or framework | [decisions/framework-selection.md](decisions/framework-selection.md) | `Directory.Packages.props`, lock files | written reason, clean audit |
| Dependency update | [recipes/bump-dependency.md](recipes/bump-dependency.md), [checklists/dependency-upgrade.md](checklists/dependency-upgrade.md) | lock files | gate, integration tests |
| Analyzers, severities, formatting | [quality/linting.md](quality/linting.md) | `.editorconfig` | gate |
| Tests, fixtures, test doubles | [quality/testing.md](quality/testing.md) | — | the test fails without the change |
| Naming, comments, API shape, review | [foundations/style-and-review.md](foundations/style-and-review.md), [checklists/pr-review.md](checklists/pr-review.md) | XML comments | review |
| CLI command | [recipes/add-cli-command.md](recipes/add-cli-command.md) | help text, README | exit codes, `--help` |
| Shared construct | [foundations/shared-constructs.md](foundations/shared-constructs.md) | `Program.cs` | it states what it owns |
| Hard-to-reverse decision | [decision-records.md](../platform/process/decision-records.md) | the superseded record | the record exists before the merge |
| Branches, commits, changelog | [git-workflow.md](../platform/process/git-workflow.md) | changelog | commit format |
| Ownership or onboarding | [handoff.md](../platform/process/handoff.md) | code owners, secrets, on-call | the new owner deploys alone |

## High-Value Boundaries

| Place | Owns |
|---|---|
| `src/<App>.Core/` | behavior, ports, role and tenant checks |
| `src/<App>.Api/Endpoints/` | translation from transport to Core. [ApiBoundary.targets](templates/ApiBoundary.targets) compiles it without Infrastructure. A review must still look for framework clients that endpoints use directly. |
| `src/<App>.Api/Telemetry/` | logs, OpenTelemetry and audit |
| `src/<App>.Infrastructure/Data/` | `DbContext`, migrations, repositories |
| `src/<App>.Infrastructure/Clients/` | typed outbound clients and their resilience |
| `src/<App>.Infrastructure/Messaging/` | broker, settlement and retries |
| `api/`, `contracts/events/` | published contracts |

## Proof Hints

- A transport change needs endpoint tests and one request against the running service.
- A persistence change needs the integration suite. A fake is not enough.
- Background work needs a stop test.
