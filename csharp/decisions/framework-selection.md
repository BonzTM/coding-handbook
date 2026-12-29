# Framework Selection

The default for each concern, and what another choice needs.

## Default Approach

Use .NET, ASP.NET Core and `Microsoft.Extensions.*` first. Add a package when it clearly improves correctness, compatibility or operation.

### Approval Questions

Answer these in the pull request before you add a package:

1. Which problem do the platform and the current packages not solve?
2. What do its maintenance, license, security record and indirect packages cost?
3. Does it hide behavior: reflection, code weaving, static state?
4. How hard is it to replace?

A choice outside the table needs an [ADR](../../platform/process/decision-records.md). It names the package, the part of the solution that may use it, the accepted risk, and what would make you remove it.

## Default Choices By Concern

| Concern | Default | With an ADR | Never |
|---|---|---|---|
| runtime | current stable .NET ([0001](0001-current-stable-dotnet.md)) | an older supported release | a preview |
| HTTP | Minimal APIs, `TypedResults` | MVC controllers | another web framework |
| request validation | `AddValidation()` with attributes | FluentValidation | validation after the data reached Core |
| server-rendered pages | Razor Pages, HTMX | Blazor | HTML from joined strings |
| browser session | cookie authentication, Data Protection | a ticket store in PostgreSQL or Redis | own session cryptography |
| gRPC | `Grpc.AspNetCore`, contract first | — | committed stubs |
| data access | EF Core with Npgsql | Dapper for a measured path; SQL Server when the organization requires it | a repository framework over `DbContext` |
| migrations | EF Core, with `--migrate` | Flyway, Liquibase, DbUp | `EnsureCreated`, a migration at a normal start |
| messaging | own ports, inbox and outbox; [NATS JetStream](../../platform/events.md#broker) when the specification names no broker | another broker, MassTransit, Wolverine | a broker type in Core |
| outbound HTTP | typed client with the standard resilience handler | an own Polly pipeline | a second retry layer |
| cache | none; then `HybridCache` | Redis or Valkey | a static dictionary |
| scheduled job | `PeriodicTimer`, or a Kubernetes `CronJob` | Quartz, Hangfire | a `Task.Delay` loop without an owner |
| JSON | `System.Text.Json` with source generation | Newtonsoft.Json | two serializers for one contract |
| mapping | by hand | Mapperly, AutoMapper | — |
| calls inside a process | the class or its port | MediatR | — |
| dependency injection | the built-in container | another container | a service locator |
| configuration | options with `ValidateOnStart` | — | `IConfiguration` in business code |
| feature flags | a property of an options class | `Microsoft.FeatureManagement`, a flag service | flags without an end date |
| secrets | environment or files from the manager of the platform | — | a secret in a file of the repository |
| logging | `ILogger<T>`, `[LoggerMessage]` | Serilog behind `ILogger<T>` | an own logging interface |
| telemetry | OpenTelemetry with OTLP | — | the Prometheus exporter for ASP.NET Core, which is only a prerelease |
| audit | JSON on standard output ([security.md](../operations/security.md#audit-logging)) | — | audit records that a log level can silence |
| money | minor units as `long`, with a currency | a money library for allocation or exchange | `double`, `float` |
| time | `TimeProvider` | — | a direct call of the system clock |
| command line | `System.CommandLine` | — | own parsing for more than one option |
| tests | xUnit v3, `Assert`, `WebApplicationFactory`, Testcontainers | FsCheck, Stryker, Verify, BenchmarkDotNet | FluentAssertions |
| test doubles | a fake that you write; NSubstitute for a wide interface that you do not own | — | Moq |
| analysis | the analyzers of the SDK ([linting.md](../quality/linting.md)) | another analyzer package | `NoWarn` |
| packages | central versions, lock files, audit | — | a floating version |
| build | `pwsh ./verify.ps1` | Nuke, Cake | a gate that needs Bash |
| container | chiseled image, not root | Native AOT, ReadyToRun | an SDK image in production |

### Packages With A Problem

| Package | Reason |
|---|---|
| Moq | A patch release collected data of developers without notice (SponsorLink). |
| FluentAssertions | Version 8 has a commercial license. `Assert` is enough. |
| AutoMapper | It has a commercial license, and its reflection hides a missing field until run time. |
| MediatR | It has a commercial license, and it hides who calls what. |

No ADR allows Moq or FluentAssertions. For the other two, the ADR answers why the reason does not apply.

### When A Framework Is Required From Outside

A specification or an organization can demand another framework. Do it, and write it down:

- The ADR says who demands it, where it may be used, what the default would have been, and which parts of this handbook it replaces. MVC controllers, for example, replace route groups and `TypedResults`.
- Everything else stays: the projects and their direction, the thin `Program.cs`, tokens, `ILogger<T>`, the error format, the tests and the gate.
- Keep its types in the host or in Infrastructure. Core does not know it.
- It permits only the named framework.

## Common Mistakes And Forbidden Patterns

- A package because it is familiar from another project.
- A framework that saves a few lines of visible code.
- A command-line tool as a package reference. It belongs into the tool manifest.
- A package with native code, when a managed one exists. It complicates the chiseled image and the three systems.
- A messaging library before order, retries and dead letters are decided.

## Verification And Proof

- The four answers are in the pull request.
- You read the change of every lock file, with the indirect packages.
- The license allows the way you ship.
- `pwsh ./verify.ps1` passes. Its restore is locked and audited.
- A choice outside the table has an ADR.
