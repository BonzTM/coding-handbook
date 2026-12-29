# Shared Constructs

The reusable parts of a service, what each one owns, and where it must stop.

## Default Approach

| Construct | Owns | Never |
|---|---|---|
| `<App>.Core` | domain types, ports, rules | HTTP, EF Core, the broker |
| `<App>.Api/Endpoints/` | routes, translation to and from Core | business rules |
| `<App>.Infrastructure/Data/` | `DbContext`, migrations, repositories | `IQueryable` or an entity to a caller, a business rule |
| `<App>.Infrastructure/Clients/` | typed HTTP clients with their resilience and the translation of their failures | a wrapper around every SDK, a retry policy for each call |
| `<App>.Infrastructure/Messaging/` | the broker adapter, settlement, retries | a decision of the domain |
| `<App>.Api/Telemetry/` | logs, OpenTelemetry, audit | a wrapper around `ILogger`, authentication, middleware with rules |
| `<App>.TestUtilities` | fakes and builders | production code, long assertion helpers |

- Create `<App>.TestUtilities` when a second test project needs the same helper. Before that, the helper stays in its test project.
- Several services in one repository may share `AddServiceTelemetry()` as a `ServiceDefaults` project. Share no more than that. The platform fixtures keep separate repositories in step.

### Constructors And Registration

- A constructor lists the real dependencies. A long list is honest: split the class, but do not hide the list behind a container.
- Each project registers its own types in one `Add<Project>()` method. Do not scan assemblies. Nobody sees what it registers.
- A tuning value belongs in a validated options class, not in a constructor parameter ([configuration.md](configuration.md)).

### Lifetime

- The host owns the process ([cancellation-and-async.md](cancellation-and-async.md#graceful-shutdown-and-draining)).
- Register a disposable resource in the container. The container disposes it at shutdown.

## Common Mistakes And Forbidden Patterns

- A `Common`, `Shared` or `Utils` project. It becomes the real architecture.
- A hidden dependency: a static, a service locator, `HttpContext` in Core, the system clock.
- A construct that takes "one more thing" because it is already there.

## Verification And Proof

- A new developer reads `Program.cs` and can name every dependency.
- You can say in one sentence what the construct owns. If not, split it.
