# Serialization

The JSON encoding boundary: how wire shapes are declared, evolved, and proven, so the contract never drifts with an internal refactor.

## Default Approach

The wire format is a contract, not a reflection of your types. Declare it explicitly on dedicated transport DTOs, control naming, omission, and unknown-member policy deliberately, and keep all encoding configuration at the boundary. The default codec is `System.Text.Json` with **source generation** — `Newtonsoft.Json` is forbidden in new code without an ADR.

This doc governs the JSON boundary. For the shape of the data behind it see [data-modeling.md](data-modeling.md); for the rules that make a shape safe to change over time see [contracts-and-compatibility.md](contracts-and-compatibility.md), which mandates stable request/response shapes and new-optional-fields as the evolution mode — both rest on the conventions specified here.

### Source-Generated Contexts At Trust Boundaries

Every trust boundary serializes through a `JsonSerializerContext` — the source generator emits the (de)serialization code at compile time, so the wire surface is a closed, reviewable set of types instead of whatever reflection finds at runtime. It is faster, trimming/AOT-safe, and — the contract point — **adding a type to the wire is a visible diff** on the context.

```csharp
[JsonSourceGenerationOptions(
    PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase,
    UseStringEnumConverter = true)]
[JsonSerializable(typeof(CreateOrderRequest))]
[JsonSerializable(typeof(CreateOrderResponse))]
[JsonSerializable(typeof(OrderListResponse))]
internal sealed partial class OrdersJsonContext : JsonSerializerContext;
```

Wire it into the host once, in `Program.cs`:

```csharp
builder.Services.ConfigureHttpJsonOptions(options =>
    options.SerializerOptions.TypeInfoResolverChain.Insert(0, OrdersJsonContext.Default));
```

- One context per transport surface (the API's DTOs), not one per type. Serializer options live on the context attribute, in one place — never scattered `new JsonSerializerOptions()` per call site, which silently forks the contract.
- Reflection-based `JsonSerializer.Serialize(value)` with ad hoc options is acceptable only for internal, non-contract uses (debug dumps, tests' expected-value construction). Contract surfaces go through the context.

### Separate DTOs From Domain Types

Wire types (DTOs) are defined next to the endpoints in `Orders.Api`; they are not your `Orders.Core` domain types. Map between them explicitly at the boundary.

```csharp
public sealed record CreateOrderResponse
{
    public required string OrderId { get; init; }
    public required OrderStatus Status { get; init; }
    public required DateTimeOffset CreatedAt { get; init; }
}

internal static class OrderMappings
{
    public static CreateOrderResponse ToResponse(this Order order) => new()
    {
        OrderId = order.Id.ToString(),
        Status = order.Status,
        CreatedAt = order.CreatedAt,
    };
}
```

- Serializing a domain type directly couples the public wire contract to internal refactors: rename a Core property and you silently break clients, or you freeze the domain model to protect the wire. The DTO breaks that coupling — the mapping function is the one place the two shapes meet.
- The mapping is plain code, tested with the endpoint, per [../services/http-services.md](../services/http-services.md) and [../recipes/add-http-endpoint.md](../recipes/add-http-endpoint.md). Do not reach for reflection-based mappers; they reintroduce the implicit coupling the DTO removed.
- The project boundary enforces the direction: `Orders.Core` has no reference to `System.Text.Json` attributes or ASP.NET — wire concerns cannot leak inward.

### Naming Policy: camelCase, Declared Once

The wire convention is **camelCase**, set once via `PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase` on the context (ASP.NET Core's web default agrees). C# properties stay PascalCase; the policy does the mapping, so a property rename is the only thing that can move a key — and that is caught by the golden tests below.

- Use `[JsonPropertyName("legacy_key")]` only to pin a deviation the contract requires (matching an external spec, preserving a historical key). Each one is a visible, deliberate exception.
- Never rely on "no policy" so keys mirror C# names verbatim — that leaks C# naming into the contract and makes every rename a silent wire change.
- One case convention per surface, uniformly. A mixed-case payload is a bug.

### The Framework Uses Its Own Options

WARNING: The options of a source-generated context do not apply when the framework uses the context only as a resolver. The web defaults accept unknown members and quoted numbers.

Copy the rules to the framework options once at startup. `OrdersJsonContext.Apply` in [exampleservice](../reference/exampleservice/README.md) does it:

```csharp
builder.Services.ConfigureHttpJsonOptions(options => OrdersJsonContext.Apply(options.SerializerOptions));
```

### Unknown-Member Policy Is Explicit

`System.Text.Json` ignores unknown members by default. The [HTTP contract](../../platform/http-contract.md#unknown-properties) decides for each side:

- A server rejects them in a request: `UnmappedMemberHandling = JsonUnmappedMemberHandling.Disallow`.
- A client and an event consumer keep the default and ignore them.

### Enums As Strings On The Wire

- Publish the lowercase names of the [HTTP contract](../../platform/http-contract.md#json). Write them in one table beside the enum (`OrderStatusNames`), and use that table for JSON and for the database.
- Read and write them with a small converter for that table. `JsonStringEnumConverter` also accepts numbers and any letter case, and its names follow the C# members.
- An unknown name is an error. Never map it to a live value.
- The enum still pins its values and reserves `Unknown = 0` ([data-modeling.md](data-modeling.md)).

### Numbers And Money

- Keep number handling strict. A quoted number is an error.
- Send money as `{"amountMinor": 1999, "currency": "USD"}`. The type is a `long` with a currency code. A decimal number loses precision in clients that read a double.
- `double` is for measurements only.
- Send an integer above 2^53 - 1 as a string. Identifiers are strings already.

### Timestamps

- Use `DateTimeOffset` for an instant. The built-in converter writes `+00:00`, and the contract needs `Z`. Register `UtcTimestampConverter`.
- Never put `DateTime` on a wire type. Its `Kind` can be unknown. See [time.md](time.md).
- Use `DateOnly` for a date and `TimeOnly` for a time of day.

### Required Properties

- Request: make a mandatory property nullable with `[Required]`, so that the response can name each missing field ([http-services.md](../services/http-services.md#request-validation)).
- Response: use the C# `required` modifier. The compiler then finds a forgotten value. Send every documented property, also when it is null.
- Event payload: use `required` and `RespectNullableAnnotations`. A consumer reports only "invalid", so it needs no list of fields.

### Polymorphism Via Declared Discriminators

When one wire field carries several shapes, declare the closed set with `[JsonPolymorphic]`/`[JsonDerivedType]` — never roll your own type-sniffing.

```csharp
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(CardPayment), "card")]
[JsonDerivedType(typeof(BankTransferPayment), "bank_transfer")]
public abstract record Payment
{
    public required MoneyResponse Amount { get; init; }
}

public sealed record CardPayment : Payment
{
    public required string Last4 { get; init; }
}

public sealed record BankTransferPayment : Payment
{
    public required string Iban { get; init; }
}
```

- The discriminator values (`"card"`) are wire contract, independent of type names — a C# rename cannot move them. Evolve the set additively per [contracts-and-compatibility.md](contracts-and-compatibility.md).
- The set is closed: an unknown discriminator fails deserialization, and serializing an undeclared derived type fails by default. Both failures are correct — do not register a catch-all.
- Deserializing to `object` or dynamic shapes at a trust boundary is forbidden. If a surface is genuinely schemaless, parse it as `JsonElement`/`JsonNode` at the edge, validate, and convert to typed values before it goes anywhere.

### Decode Defensively

Untrusted input is bounded, parsed strictly per policy, then validated — in that order.

- **Bound the body.** Kestrel enforces a default request-body limit; tighten it per endpoint where the expected payload is small (`[RequestSizeLimit]` on controllers, `IHttpMaxRequestBodySizeFeature` or route-group conventions for minimal APIs). An endpoint that accepts a JSON command has no business reading tens of megabytes.
- **Depth is bounded** by `JsonSerializerOptions.MaxDepth` (default 64) — do not raise it for a trust boundary.
- **Deserialization never validates business rules.** After a successful bind, the built-in minimal-API validation runs DataAnnotations on the request DTO and rejects with a ProblemDetails response; deeper invariants are enforced by domain constructors ([data-modeling.md](data-modeling.md)). The pipeline order and error mapping live in [../services/http-services.md](../services/http-services.md).

### Error Responses

The error body is a wire type like any other: `ProblemResponse`. The [HTTP contract](../../platform/http-contract.md#errors) defines it, and [http-services.md](../services/http-services.md#error-responses) shows how to write it for every failure.

## Common Mistakes And Forbidden Patterns

- Serializing `Orders.Core` domain types directly on the wire, or putting `[JsonPropertyName]`/converter attributes on domain types instead of DTOs.
- `new JsonSerializerOptions { ... }` scattered per call site — the contract forks silently; options live on the context.
- Relying on default (reflection, PascalCase) serialization so a C# rename silently changes a wire key.
- Enums as numbers on the wire, or accepting integer enum values on a strict surface.
- Money as `double`, or `AllowReadingFromString` enabled on a contract surface to paper over a sloppy client.
- `DateTime` on a DTO instead of `DateTimeOffset`/`DateOnly`, or a repo-wide custom timestamp format.
- Optional-by-accident: contract-mandatory members not marked `required`, so a missing field materializes a defaulted object instead of an error.
- Unknown-member policy unstated: strict surfaces silently ignoring typos, or public surfaces set to Disallow so every additive producer change breaks old consumers.
- Hand-rolled polymorphism (type-sniffing on a magic field, deserializing to `JsonNode` and switching) instead of `[JsonPolymorphic]` declared discriminators.
- Returning a bare `{"error":"..."}` string or an ad hoc per-endpoint error shape instead of ProblemDetails.
- Leaking exception text or stack traces into a 5xx body; the problem body must be opaque, with detail in the logs under the `requestId`.
- Treating the HTTP status as the only error signal — omitting a stable `type`, so two distinct `404`s are indistinguishable to the client.
- Adding `Newtonsoft.Json` (or `[JsonObject]`-era patterns) to new code without an ADR.

## Verification And Proof

- run `pwsh ./verify.ps1` — restore (locked), format-check, build (warnings-as-errors), test, audit

The serialization boundary is done when:

- every wire type is registered on the source-generated context, has a **round-trip test** (serialize then deserialize yields an equal value) and a **golden test** asserting exact bytes/keys, so a rename, casing slip, or converter change is caught as a diff.
- decode tests prove the unknown-member policy for each surface: strict surfaces **reject** an unknown member; additive surfaces **ignore** it without error.
- enum tests prove names round-trip, an unknown name is rejected, and (on strict surfaces) an integer payload is rejected.
- `required`-member tests prove a payload missing a mandatory field fails deserialization; tri-state fields (present-null vs absent vs value) decode distinctly where the contract needs the distinction.
- money tests prove `decimal` round-trips exactly; any string-serialized `long` field has an explicit converter test.
- polymorphic surfaces have per-discriminator round-trip tests plus a test that an unknown discriminator fails.
- a body-size cap is enforced and tested (oversized body is rejected, not buffered to OOM).
- a **golden test pins the ProblemDetails envelope** — exact keys, the `type` URI, the `errors` shape, `requestId` present — so a thinning or rename of the error contract shows up as a diff, the same way response goldens do.
- a validation-failure test asserts the response carries field-keyed `errors` entries, not just a top-level title.
- a 5xx test asserts the body carries **no internal detail** — generic `type`/`title`, a `requestId` present, none of the exception text — while the detail is confirmed in the log line for that id.

## Where To Go Next

- [data-modeling.md](data-modeling.md) — the domain shapes behind the DTO, typed IDs, and where validation lives.
- [contracts-and-compatibility.md](contracts-and-compatibility.md) — why stable shapes and additive-only evolution are the rule this doc implements.
- [../services/http-services.md](../services/http-services.md) — where DTOs, binding, validation, and the ProblemDetails mapping live in an endpoint.
- [../recipes/add-http-endpoint.md](../recipes/add-http-endpoint.md) — the end-to-end recipe that wires a DTO to a route.
- [time.md](time.md) — the instant/zone discipline behind `DateTimeOffset` on the wire.
