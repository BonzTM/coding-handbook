# Maintainer Reference

The architecture as a whole, and the reasons behind the defaults. Read [AGENTS.md](AGENTS.md) for the rules. Read this page when a change crosses projects or questions a default.

## Architecture

```text
             Orders.Api  (host: HTTP, gRPC or worker)
              |      \
              |       \ only Program.cs
              v        v
        Orders.Core <- Orders.Infrastructure  (EF Core, broker, clients)
```

- Core holds the behavior and the ports. Tests need no host, no database and no broker for it.
- The compiler enforces the direction, because a missing project reference is an error. The host still needs a reference to Infrastructure for `Program.cs`, so the gate compiles the host a second time without it ([ApiBoundary.targets](templates/ApiBoundary.targets)).
- The [platform](../platform/README.md) sets everything that another service can see. This handbook only says how C# implements it.
- [shared-constructs.md](foundations/shared-constructs.md) says what each folder owns.

## Life Of A Process

1. The host reads the settings. Each options class is validated, and a wrong value ends the process before a listener opens.
2. `--migrate` applies the migrations and ends. Every other start continues.
3. The listener opens. `/livez` answers. `/readyz` waits for the database, the signing keys and the broker.
4. Requests and events run. Each one has a deadline and a token.
5. On SIGTERM, readiness fails first and the listener still accepts. Then accepted work finishes inside the budget. Telemetry is flushed last. [cancellation-and-async.md](foundations/cancellation-and-async.md#graceful-shutdown-and-draining) has the order.

Describe an exception in the README of the project.

## Reasons Behind The Defaults

| Default | Reason |
|---|---|
| platform libraries before packages | Somebody must learn, update, audit and debug every package. Several popular ones changed to a commercial license ([framework-selection.md](decisions/framework-selection.md)). |
| three projects, not more | Each boundary costs mapping code. These three separate what changes for different reasons. |
| EF Core without a repository framework | It already is a unit of work. A general layer hides the queries, and their cost with them. |
| fakes, not mocks | A fake survives a refactoring. A mock repeats the implementation. |
| real PostgreSQL in tests | Constraints, locks, retries and lost commits exist only there. |
| generated JSON code | The published types are a visible list, and a new one shows in a review. |
| authentication on by default | A forgotten setting must stop the start, not open the service. |
| the tag is the version | A second place for the version disagrees sooner or later ([ADR](decisions/0002-release-tag-is-the-version.md)). |
| the newest stable .NET | An upgrade each year is small. An upgrade after three years is a project ([ADR](decisions/0001-current-stable-dotnet.md)). |

## Failure Patterns

| Symptom | Likely cause | First step |
|---|---|---|
| tests pass, the deployment fails | only fakes were tested | add an integration test, and start the image |
| responses are slow, the processor is idle | blocked threads | search for `.Result` and `.Wait()`; look at the thread-pool queue |
| "the connection pool has been exhausted" | a slow query, or too many replicas for the pool size | [pool sizing](services/database.md#connection-pool-sizing) |
| work is lost at a deployment | `stoppingToken` cancels accepted work | give the item its own timeout |
| a write happened twice | a side effect inside a retried transaction | [transaction rules](services/database.md#transaction-rules) |
| healthy messages are dead letters | an outage was counted as attempts | [outages](services/eventing-and-messaging.md#retries-outages-and-dead-letters) |
| the metrics store grows without end | an identifier is an attribute | keep it in the log |
| a setting fails only in production | no validation at the start | `ValidateOnStart` |
| green on Linux, red on Windows | an open file, a separator, a culture | [cross-platform.md](foundations/cross-platform.md) |
| `Program.cs` grows with every feature | a rule in the wrong project | move it to Core, and the registration to its project |

## Sources

- [.NET releases and support](https://learn.microsoft.com/dotnet/core/releases-and-support)
- [Minimal APIs](https://learn.microsoft.com/aspnet/core/fundamentals/minimal-apis)
- [Generic host](https://learn.microsoft.com/dotnet/core/extensions/generic-host) and [options](https://learn.microsoft.com/dotnet/core/extensions/options)
- [Logging source generator](https://learn.microsoft.com/dotnet/core/extensions/logger-message-generator)
- [EF Core migrations](https://learn.microsoft.com/ef/core/managing-schemas/migrations/) and [connection resiliency](https://learn.microsoft.com/ef/core/miscellaneous/connection-resiliency)
- [System.Text.Json source generation](https://learn.microsoft.com/dotnet/standard/serialization/system-text-json/source-generation)
- [Observability with OpenTelemetry](https://learn.microsoft.com/dotnet/core/diagnostics/observability-with-otel)
- [Central package management](https://learn.microsoft.com/nuget/consume-packages/central-package-management) and [package auditing](https://learn.microsoft.com/nuget/concepts/auditing-packages)
