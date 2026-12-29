# Errors and Logging

When to throw, when to return, and where to log. The wire format of errors is in the [HTTP contract](../../platform/http-contract.md#errors), and the log fields are in the [operations contract](../../platform/operations.md#logs).

## Default Approach

### Exceptions

- Throw the type that names the failure. `throw new Exception(...)` is forbidden.
- Add context when a failure crosses a boundary: a repository, a client, a consumer. Keep the cause: `throw new OrderStoreUnavailableException("...", ex)`. Do not add it in every method.
- Rethrow with `throw;`. `throw ex;` deletes the stack trace.
- Catch only where you can act: map, retry with a limit, use another way, or add context. A `catch` that only logs and rethrows can go.
- Use a filter: `catch (X ex) when (...)`. It runs before the stack unwinds.
- `OperationCanceledException` of the caller's token is not an error. Let it pass ([cancellation-and-async.md](cancellation-and-async.md#cancellation-semantics)).

```csharp
public sealed class OrderNotFoundException(OrderId orderId)
    : Exception("The order was not found.")
{
    public OrderId OrderId { get; } = orderId;
}
```

- Derive from `Exception`, end the name in `Exception`, and seal it. `ApplicationException` has no use.
- Carry the data as properties. Nobody parses a message.
- Write one type for each condition that a caller distinguishes. Do not build a hierarchy in advance.
- A type that wraps another one has a constructor with `(string message, Exception inner)`.
- A domain exception lives in Core, a wrapper in Infrastructure.
- CA1032 is off in the [.editorconfig](../templates/.editorconfig). It demands constructors without data, for example an `OrderNotFoundException` without an order.

### When To Return Instead

A thrown exception is slow, and its signature is invisible. Return an expected outcome:

- `bool TryParseSku(string raw, out Sku sku)` for a parser or a lookup.
- A closed set of records when every caller must decide:

```csharp
public closed record PlaceOrderResult
{
    public sealed record Placed(OrderId Id) : PlaceOrderResult;
    public sealed record OutOfStock(Sku Sku) : PlaceOrderResult;
}
```

- If every caller handles it, it is a result. If only a boundary handles it, it is an exception. Never use both for one condition.
- A general `Result<T>` type needs an ADR. Model the outcomes of the use case.
- CA1034 is off, so that the cases can be nested.

### Error Categories

| Kind | Example | Handled by |
|---|---|---|
| defect | `ArgumentException`, `InvalidOperationException` | nobody. Repair the caller. |
| domain exception | `OrderNotFoundException` | the boundary, with one problem kind |
| domain result | `OutOfStock` | every caller |
| dependency failure | `NpgsqlException`, `DependencyUnavailableException` | the retry of the client, then the boundary with 503 |

### Exceptions At The Boundary

`ProblemExceptionHandler` maps exceptions for HTTP ([wiring](../services/http-services.md#error-responses)). `ExceptionMappingInterceptor` does it for gRPC, and `DeliveryHandler` for events.

- An unknown exception becomes an opaque 500. The framework logs it once at `Error`. The client gets the request ID.
- A domain exception maps to a problem kind in one switch. An endpoint has no `try`.
- An exception that you map to a 5xx needs your own log record, because the framework skips a handled one.
- `DbUpdateConcurrencyException` can hide a deadlock. Check the inner exception before you map it to a conflict ([database.md](../services/database.md#concurrency-tokens)).

### Structured Logging

```csharp
[LoggerMessage(Level = LogLevel.Information, Message = "order placed")]
private partial void LogPlaced(OrderId orderId, int lineCount);
```

- Inject `ILogger<T>`. There is no static logger.
- Write each log call with `[LoggerMessage]`. CA1848 finds the others.
- The message is fixed text. Each parameter becomes a field, without a placeholder in the text. The [.editorconfig](../templates/.editorconfig) allows that (SYSLIB1015). Never build the message with `$"..."`.
- The text of a foreign exception can quote data. The formatter writes only [safe texts](../operations/observability.md#logging), so put no value into the message of your own exceptions. Carry it as a property.
- `PlatformLogFormatter` adds the request ID, the trace and the service ([observability.md](../operations/observability.md#logging)). It reads only `request_id` from a scope. Add a key there before you depend on another one.
- Never log a secret, a token, a connection string, personal data or a body ([data-handling.md](../../platform/process/data-handling.md)).

#### Restricted Data

Mark each [`restricted`](../../platform/process/data-handling.md#classification) property with a classification attribute. The generated log code then erases it. It needs the packages `Microsoft.Extensions.Compliance.Redaction` and `Microsoft.Extensions.Telemetry`.

```csharp
public static class DataTaxonomy
{
    public static DataClassification Restricted { get; } = new("Orders", nameof(Restricted));
}

public sealed class RestrictedAttribute() : DataClassificationAttribute(DataTaxonomy.Restricted);

public sealed record Customer(string Id, [property: Restricted] string Email);

internal static partial class CustomerLog
{
    [LoggerMessage(LogLevel.Information, "customer updated")]
    public static partial void CustomerUpdated(ILogger logger, [LogProperties] Customer customer);
}
```

```csharp
builder.Logging.EnableRedaction();
builder.Services.AddRedaction(redaction =>
    redaction.SetRedactor<ErasingRedactor>(new DataClassificationSet(DataTaxonomy.Restricted)));
```

- `customer.Email` as a message argument, or inside an interpolated string, bypasses the redaction.
- `HmacRedactor` keeps values comparable between log lines. It is experimental and raises `EXTEXP0002` ([Microsoft](https://learn.microsoft.com/en-us/dotnet/core/extensions/data-redaction)).
- Test it with the fake redactor from `Microsoft.Extensions.Compliance.Testing`.

### Log Levels Contract

| Level | Meaning | Production |
|---|---|---|
| `Trace` | content for local debugging | never |
| `Debug` | steps of a flow | off; on for one category during an incident |
| `Information` | an event with a meaning for the business or the operator | on |
| `Warning` | a problem that the code handled, for example a retry | on |
| `Error` | an operation failed, and somebody may have to act | on, with alerts |
| `Critical` | the process or a dependency is unusable | on, with a page |

## Log Placement Rules

- One failure has one `Error` record, at the boundary that handles it. The layers below add context and throw.
- The middleware writes one access record for each request. An endpoint writes none.
- A worker logs failures, retries and dead letters. The host logs start and stop.
- A client or a repository logs a retry or a slow dependency when an operator needs it.
- Core and libraries never log. The host decides what matters.

## Common Mistakes And Forbidden Patterns

- `catch (Exception)` outside a boundary or the loop of a worker. An empty `catch` anywhere.
- An exception for the normal flow, for example `FormatException` in a loop. Use `TryParse`.
- The text of an exception in a response.
- A cancellation at shutdown that is logged as an error.
- String codes in the code. The published codes exist only in `ProblemKinds`.
- One exception type for all failures of the service.

## Verification And Proof

- Each domain exception has a test for its status and code.
- An unhandled exception gives a 500 without its text, and exactly one `Error` record with its type and stack. The record has the text only when `ErrorText` knows that it is safe.
- Tests check the fields of a log record, not the message.
- Run `pwsh ./verify.ps1`.
