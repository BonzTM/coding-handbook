# Data Modeling

How to choose and write a type, so that a wrong value does not compile or cannot be created.

## Default Approach

| Kind | Use for | Equality |
|---|---|---|
| `readonly record struct` | a small value of a few fields: an ID, a quantity | by value, no allocation |
| `sealed record` | an immutable value with several fields: money, an address, an event | by value |
| `class` | an entity with identity and a life cycle, and everything that EF Core tracks | by identity |

- A mutable struct is forbidden. Each assignment copies it, and a write to the copy is lost.
- Do not use a record as a tracked entity. Its equality by value conflicts with identity, and `with` makes a copy that EF Core does not know.
- Seal a type unless it is designed for inheritance. Equality over a record hierarchy surprises.

### Records For Immutable Domain Values

```csharp
public sealed record Address
{
    public required string Street { get; init; }
    public required string City { get; init; }
    public string? Unit { get; init; } // absent means "no unit"
}
```

`required` with `init` is the default. The compiler then rejects a missing field. A setter needs a reason.

### Validation At Construction

Check an invariant in one place: the constructor or the factory that is the only way to get the object. No later code checks it again.

```csharp
public Money(long amountMinor, string currency)
{
    ArgumentOutOfRangeException.ThrowIfNegative(amountMinor);
    if (currency is not { Length: 3 } || !currency.All(char.IsAsciiLetterUpper))
    {
        throw new ArgumentException("A currency is three uppercase letters.", nameof(currency));
    }

    (AmountMinor, Currency) = (amountMinor, currency);
}
```

- Never offer a half-built object: settable properties with an order that nobody wrote down, or a default that runs and is wrong.
- The wire type validates the input ([serialization.md](serialization.md)). The constructor protects the invariant.

### Enums: Explicit Values, Reserved Zero, Names On The Wire

Any integer converts to an enum, and a forgotten value is 0. So:

```csharp
public enum OrderStatus
{
    Unknown = 0, // never valid input, never stored
    Pending = 1,
    Shipped = 2,
}
```

- Write every value. An inserted member would otherwise renumber the ones after it, and stored data changes its meaning.
- Reserve 0 for `Unknown`. A missing value would otherwise become a valid first state.
- Convert names in one table with a `switch` ([OrderStatusNames](../reference/exampleservice/README.md)). JSON, the database and the logs use these names.
- `Enum.TryParse` accepts "2" and "99". Parse names only, and never trust a cast integer.
- A new member can break a consumer. See [contracts-and-compatibility.md](contracts-and-compatibility.md).

### Strongly-Typed IDs

```csharp
public readonly record struct OrderId(Guid Value)
{
    public static OrderId New() => new(Guid.CreateVersion7());
    public override string ToString() => Value.ToString();
}
```

- A method with three `Guid` parameters accepts them in any order. With an ID type for each, a wrong order does not compile. Do the same for a value with a unit.
- Register one EF Core converter for each type ([database.md](../services/database.md#typed-ids)). A wire type holds the ID as a string.

### ID Generation

- The server creates IDs as UUIDv7. They sort by time, so new rows go to the end of the index. A random UUID scatters them.
- Accept an ID from a client only when the client owns the identity. Validate it, and let a unique constraint answer a duplicate with a conflict.
- Never publish a sequential number. Anyone can count through it, and it shows your volume. It may exist inside the database.

### Optional Values

- `T?` means that absence has a meaning in the domain. Everything else is non-nullable, and nobody checks it.
- No sentinel: not `""`, `0`, `-1`, `Guid.Empty` or `DateTimeOffset.MinValue`. The compiler cannot see it, and it looks valid.
- No `null!` or `default!` in domain code. It turns the check off. EF Core constructors are the exception, with a comment.
- A nullable column maps to a nullable property. Decide in the mapping what null means before the value reaches Core.
- A lookup returns `T?` or `bool TryGet(...)`.
- Annotations protect only code that you compile. Validate input at the boundary.

### Collections

- A collection is never null. No result is `[]`.
- Expose `IReadOnlyList<T>`, not `List<T>`. A caller could otherwise add and clear behind your back.
- Copy a collection that you receive: `_lines = [.. lines];`. The caller could change it later.
- `IReadOnlyList<T>` is a view. When the caller must keep a stable copy, give an `ImmutableArray<T>`.
- `IEnumerable<T>` is for a stream. For a finished list it hides the count and invites a second enumeration.
- Use `TryGetValue`. A missing key is not an exception.

### Shared State

Change a value with `with` and not in place. When several threads must share mutable state, keep it private and lock it inside its type ([cancellation-and-async.md](cancellation-and-async.md#primitive-selection)).

## Common Mistakes And Forbidden Patterns

- An enum without values or without `Unknown = 0`.
- A bare `Guid` as a parameter for an ID.
- A sentinel value, or `null!` to silence the compiler.
- A public `List<T>`, a null collection, or a stored collection of the caller.
- A mutable struct.
- A public sequential ID.

## Verification And Proof

- Each enum has a test that every name round-trips and that an unknown name, a number and another letter case fail.
- Each type with an invariant has a test for each rejected value.
- Each typed ID round-trips through the database.
- A test changes the collection of the caller after construction. The object does not change.
- Equality has a test when the type is a dictionary key.
- Run `pwsh ./verify.ps1`.
