# Style and Review

How C# code looks here, and what a reviewer asks. [.editorconfig](../templates/.editorconfig) decides formatting, naming and `var`, and the build enforces it. Change that file when you disagree. Do not discuss it in a pull request.

## Default Approach

### Files

- One top-level type in a file, with the name of the type. A small enum or record that belongs only to that type may stay with it. The wire types of one resource may share a file, because they change together.
- Use file-scoped namespaces. The namespace is the folder.
- Do not use `#region`. Split the class.

### Naming

| Item | Form | Example |
|---|---|---|
| type, method, property, constant | PascalCase | `OrderService` |
| local, parameter | camelCase | `orderId` |
| private field | `_camelCase` | `_orders` |
| interface, type parameter | prefix `I`, `T` | `IOrderRepository`, `TKey` |
| method that returns a task or an async stream | suffix `Async`, also when private | `CreateAsync` |
| acronym | two letters stay large, longer ones are words | `IO`, `HttpClient`, `OrderId` |

- Do not shorten words (`cfg`, `mgr`), and do not put the type into a name (`strName`). Nobody finds them again.
- Do not repeat the namespace: `Orders.Core.Order`, not `OrdersOrder`. Give a type a name that is clear without its namespace: `PricingCalculator`, not `Calculator`.
- A short name is fine in a loop of three lines. A field needs a full one.

### Documentation

- An XML comment states the contract: conditions, exceptions, null, thread safety, who disposes the result. Delete a comment that repeats the name.
- A library documents every public member (CS1591). A service documents its ports, its wire types and its shared constructs.
- Comments of wire types appear in the public OpenAPI document. Write them for the client.
- Use `<exception cref>` for each exception that you throw on purpose, and `<inheritdoc/>` on an implementation. A `cref` breaks the build after a rename, and a name in plain text does not.
- Mark an old member with `[Obsolete]`. Nobody reads a note in a changelog at the call site.
- Architecture notes live in the repository, and change in the same pull request.
- A comment in the code explains why, not what.

### API Shape

- Use the least visibility: `internal` and `sealed` until somebody needs more.
- Accept the smallest type that you need, for example `IReadOnlyList<T>`. Return a concrete type.
- Get dependencies through the constructor. Do not pass `IServiceProvider` around.
- Avoid boolean parameters. `Publish(order, true, false)` says nothing. Use an enum or a second method.
- No mutable static state. `static readonly` is for data that never changes.

### Code Shape

- Leave early, and keep the main path at the left. Begin with `ArgumentNullException.ThrowIfNull(x)`. More than three levels of nesting are a reason for a new method.
- Use an expression body for one short definition, for example `public int Count => _lines.Count;`.
- Use `var` when the right side shows the type.
- Use a pattern in place of a test and a cast: `if (payment is CardPayment card)`.
- Map a closed set with a `switch` expression. For an enum, the last arm throws `UnreachableException`. A default value would hide a new member. A closed hierarchy needs no last arm, because the compiler checks it.
- Prefer an immutable value that you change with `with` ([data-modeling.md](data-modeling.md)).

### LINQ

- Keep a chain to about three operators. Give the parts names after that.
- A lambda has no side effect. For a change, a log or I/O, write a loop.
- End a query with `ToList()` or `ToArray()` when it leaves the method or runs twice. A lazy query over a closed `DbContext` fails later.
- Use method syntax. Query syntax is for a join that it makes clearer.
- In a hot path that you measured, write a loop.
- A query over EF Core becomes SQL and has its own rules ([database.md](../services/database.md)).

## Common Mistakes And Forbidden Patterns

- An interface with one implementation and no test that needs it, a generic type with one use, or a class named `Helper` or `Manager`.
- A comment such as `Gets the name.` on `Name`.
- A `switch` with a silent default.
- A LINQ chain that a reader must simulate.
- A mutable struct, or a public `List<T>`.

## Review Questions

| Question | Finds |
|---|---|
| Does Core still know nothing of HTTP, EF Core and the broker? | a broken boundary |
| Is only that public which a caller needs? | accidental API |
| Do errors, logs and metrics follow the existing way? | a special case |
| Would a new developer find this code from its name? | logic in the wrong place |
| Can a smaller type or a deletion do the same? | speculative code |
| What happens when a new enum member or a new case appears? | silent wrong results |
| Can each new test fail for the right reason? | tests of the implementation |

[pr-review.md](../checklists/pr-review.md) is the complete list.

## Verification And Proof

- `dotnet format --verify-no-changes` finds nothing.
- Read the XML comments of a public API like a new caller. The exceptions in them are the ones that the code throws.
- Run `pwsh ./verify.ps1`.
