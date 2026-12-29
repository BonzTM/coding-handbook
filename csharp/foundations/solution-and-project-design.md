# Solution And Project Design

Where code belongs, who may reference whom, and what is public.

## Default Approach

A service has three projects: `<App>.Api`, `<App>.Core` and `<App>.Infrastructure`. A missing project reference is a rule that the compiler checks. A folder name is only a request.

### Dependency Direction

| Project | References | Never |
|---|---|---|
| Core | the base library and packages of abstractions | ASP.NET Core, EF Core, a broker, another project |
| Infrastructure | Core, EF Core, Npgsql, client libraries | the host, anything of HTTP |
| Api | Core. Infrastructure only from `Program.cs` | an Infrastructure type in an endpoint or a filter |
| tests | the projects that they test | nothing references a test project |

The host references Infrastructure only so that `Program.cs` can connect the parts. The gate checks this: [ApiBoundary.targets](../templates/ApiBoundary.targets) compiles the host again without `Program.cs` and without the Infrastructure reference. An endpoint that uses such a type does not compile there. The check removes project references only, so look for third-party clients in a review.

Another project needs an answer to three questions: what does it own, who references it, and which contract does that create? `Domain`, `Application`, `Abstractions` and `Contracts` for one service are too many.

### Interfaces

- Put an interface where it is used, not where it is implemented. Core uses the database, so `IOrderRepository` lives in Core, and Infrastructure implements it.
- Keep one to three members. A wide interface is a class in disguise.
- Name it for the need of the caller: `IPaymentGateway`, not `IStripeWrapper`.
- Write one when a second implementation or a fake needs it. Otherwise use the class.
- Take an interface, return a concrete type.

```csharp
namespace Orders.Core.Orders;

public interface IOrderRepository
{
    Task<Order?> GetAsync(TenantId tenantId, OrderId id, CancellationToken cancellationToken);
}
```

- Do not write `IRepository<T>` or a unit of work over EF Core. EF Core already is one, and the general shape hides the queries that you need.

### Accessibility

- Start with `internal`. Use `public` when another project needs the type. In a library, `public` is a promise ([contracts-and-compatibility.md](contracts-and-compatibility.md)).
- `InternalsVisibleTo` names the matching test project and nothing else. When another production project needs an internal type, the boundary is wrong. Move the type, or add a port.

### Namespaces And Files

- The namespace is the folder: `src/Orders.Core/Pricing/` is `Orders.Core.Pricing`.
- Name it for its subject. `Utils`, `Helpers`, `Common`, `Models` and `Services` collect everything.
- Split files by subject, not by kind. No `Interfaces.cs` and no `Models.cs`.
- [style-and-review.md](style-and-review.md#files) has the rules for one file.

### Generics

- Use a type parameter when only the type changes. Use an interface when the behavior changes.
- Write the concrete version first. Generalize at the second real use.
- Give the smallest constraint, for example `notnull` for a key. A cast of `T` in the body shows a wrong design.
- When the signature needs a paragraph of explanation, write two methods.

### Constructor Design

```csharp
public sealed partial class OrderDispatcher(
    IOrderPublisher publisher,
    IOptions<DispatchOptions> options,
    TimeProvider time,
    ILogger<OrderDispatcher> logger)
```

- A dependency is a parameter. A setting is a property of a validated options class.
- A type outside the container takes the options object directly.
- Never inject `IServiceProvider` or read `HttpContext.RequestServices` in business code. A worker that creates a scope for each message is the exception.

## Common Mistakes And Forbidden Patterns

- A `Shared` project that breaks a circular reference. It then becomes the center.
- An EF Core entity configuration or a wire type in Core.
- An interface for every class.
- `public` on everything.
- `InternalsVisibleTo` between production projects.

## Verification And Proof

- The build and the second build of the host pass. Add an Infrastructure type to an endpoint once, and see the gate fail.
- Each `InternalsVisibleTo` names a test project.
- For each interface, name its user and its second implementation or fake.
- For each type parameter, name the duplicate code that it removes.
- Run `pwsh ./verify.ps1`.
