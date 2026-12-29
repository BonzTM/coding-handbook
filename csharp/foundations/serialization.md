# Serialization

How C# code reads and writes JSON. The names, formats, error shape and list shape are in the [HTTP contract](../../platform/http-contract.md).

## Default Approach

- Use `System.Text.Json` with a source-generated `JsonSerializerContext`. `Newtonsoft.Json` needs an ADR: two serializers in one service have two sets of options, and so two different contracts.
- Declare a separate wire type for each body, beside the endpoints. Map it by hand.

### Source-Generated Contexts At Trust Boundaries

```csharp
[JsonSourceGenerationOptions(
    PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase,
    UnmappedMemberHandling = JsonUnmappedMemberHandling.Disallow,
    Converters = [typeof(OrderStatusConverter), typeof(UtcTimestampConverter)])]
[JsonSerializable(typeof(CreateOrderRequest))]
[JsonSerializable(typeof(OrderResponse))]
internal sealed partial class OrdersJsonContext : JsonSerializerContext;
```

- Use one context for each surface. A new wire type is then a visible line in a review.
- Keep the options on the context. A `new JsonSerializerOptions()` at a call site is a second contract.
- Reflection-based serialization is for debugging and for expected values in tests only.

WARNING: The options of the context do not apply when the framework uses it only as a resolver. The web defaults accept unknown members and quoted numbers.

Copy the rules to the framework once at startup. `OrdersJsonContext.Apply` in [exampleservice](../reference/exampleservice/README.md) does it:

```csharp
builder.Services.ConfigureHttpJsonOptions(options => OrdersJsonContext.Apply(options.SerializerOptions));
```

### Separate Wire Types From Domain Types

```csharp
public static OrderResponse ToResponse(this Order order) => new()
{
    Id = order.Id.ToString(),
    ExternalReference = order.ExternalReference,
    CustomerId = order.CustomerId,
    Quantity = order.Quantity,
    Total = new MoneyResponse(order.Total.AmountMinor, order.Total.Currency),
    Status = order.Status,
    Version = order.Version,
    CreatedAt = order.CreatedAt,
    UpdatedAt = order.UpdatedAt,
};
```

- A renamed property in Core would change the contract, if Core types were on the wire. The mapping is the one place where both shapes meet.
- Do not use a mapper that works by reflection. It brings the hidden coupling back.
- Core has no JSON attribute and no converter.

### Names

- `CamelCase` is set once on the context. Never rely on "no policy", which publishes the C# names.
- Use `[JsonPropertyName]` only for a name that an external contract dictates.

### Unknown-Member Policy Is Explicit

`System.Text.Json` ignores unknown members by default.

| Input | Unknown members |
|---|---|
| request that this service owns | reject, with `UnmappedMemberHandling.Disallow` |
| response of another service | ignore |
| event | ignore |

### Enums As Strings On The Wire

- Write the published names in one table beside the enum (`OrderStatusNames`). Use that table for JSON and for the database.
- Read and write them with a small converter for that table. `JsonStringEnumConverter` also accepts numbers and any letter case, and its names follow the C# members.
- An unknown name is an error. Never map it to a live value.
- Never write a number. Nobody can read it, and a new order of the members changes its meaning.
- The enum pins its values and reserves `Unknown = 0`, because a missing member becomes the default value ([data-modeling.md](data-modeling.md)).

### Numbers And Money

- Keep number handling strict. With `AllowReadingFromString`, two clients send two types for one field, and both become the contract.
- Money is a `long` in the minor unit with a currency code. Never `double` or `float`, which cannot hold 0.10.
- `double` is for measurements and ratios.
- Send an integer above 2^53 - 1 as a string, with a converter on that property.

### Timestamps

- Use `DateTimeOffset` for an instant. The built-in converter writes `+00:00`, and the contract needs `Z`. Register `UtcTimestampConverter`.
- Never put `DateTime` on a wire type. Its `Kind` can be unknown. See [time.md](time.md).
- Use `DateOnly` for a date and `TimeOnly` for a time of day. Do not send a midnight timestamp for a date.
- Another format needs an external contract and its own converter.

### Required Properties

| Type | Rule | Reason |
|---|---|---|
| request | nullable property with `[Required]` | the response names each missing field ([http-services.md](../services/http-services.md#request-validation)) |
| response | C# `required` | the compiler finds a forgotten value |
| event | C# `required` with `RespectNullableAnnotations` | a consumer only needs to know that the event is invalid |

- `required` checks presence. The value needs its own validation.
- Send every documented property, also when it is null.
- "Absent", "null" and "a value" are three states. Choose for each field what they mean, and test it.

### Polymorphism Via Declared Discriminators

```csharp
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(CardPayment), "card")]
[JsonDerivedType(typeof(BankTransferPayment), "bank_transfer")]
internal abstract record Payment
{
    public required MoneyResponse Amount { get; init; }
}
```

- The discriminator is part of the contract. A renamed C# type does not change it.
- The set is closed. An unknown discriminator and an undeclared type both fail. Do not add a catch-all.
- Do not deserialize to `object`, and do not inspect a field by hand. For data without a schema, use `JsonElement`, validate it, and convert it at the edge.

### Decode Defensively

1. Bound the body ([limits](../services/http-services.md#limits)). Keep `MaxDepth` at its default of 64.
2. Parse strictly.
3. Validate the form with attributes.
4. Check the rules in the constructor of the domain type.

### Error Responses

The error body is a wire type like any other: `ProblemResponse`. See [http-services.md](../services/http-services.md#error-responses).

## Common Mistakes And Forbidden Patterns

- A Core type in a response, or a JSON attribute on a Core type.
- Options at a call site.
- An enum as a number, or a converter that also accepts numbers.
- A decimal number for money.
- A mandatory property that silently gets its default value.
- A strict parser in a client or a consumer.

## Verification And Proof

- A golden test pins the exact bytes of each response, of the problem body and of each event schema. A rename then shows as a diff.
- Tests send an unknown member, a wrong type, a missing member, a number for an enum, an unknown enum name and a quoted number. Each one is a 400 that names the field.
- A client or consumer test adds an unknown member and succeeds.
- A polymorphic type has a test for each discriminator and for an unknown one.
- A body over the limit gives 413.
- A 5xx body holds no text of the exception. The log record with the same request ID has its type and stack.
- Run `pwsh ./verify.ps1`.
