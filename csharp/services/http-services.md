# HTTP Services

The shape of an ASP.NET Core API. The wire format belongs to the [HTTP contract](../../platform/http-contract.md). This page says how to implement it in C#. [exampleservice](../reference/exampleservice/README.md) is the compiled version of every rule here.

## Default Approach

- Use Minimal APIs with route groups and `TypedResults`. MVC controllers need an ADR ([framework-selection.md](../decisions/framework-selection.md)).
- An endpoint binds, calls one use case in `Orders.Core`, and maps the result. It holds no business rule.
- Core checks the role and the tenant. The route policy is the first check, not the only one ([security.md](../operations/security.md#authorization)).

### Minimal Layout

```text
src/Orders.Api/
  Program.cs       composition root and middleware order
  Endpoints/       one static class for each resource
  Contracts/       wire types and the JSON context
  Errors/          one error format
  Idempotency/     the key header and the stored response
  Lifecycle/       probes, drain and shutdown budgets
  Middleware/      request ID, security headers, access log
  OpenApi/         the document transformers
  Telemetry/
api/openapi.json   the committed contract
```

### Routing Pattern

```csharp
var group = routes.MapGroup(string.Empty)
    .WithTags("Orders")
    .RequireRateLimiting(OrdersRateLimitingExtensions.PerClientPolicy);

group.MapGet("/orders/{id:guid}", GetOrder)
    .WithName("GetOrder")
    .RequireAuthorization(OrdersPolicies.Read);

private static async Task<Ok<OrderResponse>> GetOrder(
    Guid id, ClaimsPrincipal user, OrderService orders, CancellationToken cancellationToken)
{
    var order = await orders.GetAsync(user.RequiredCaller(), new OrderId(id), cancellationToken);
    return TypedResults.Ok(order.ToResponse());
}
```

- Return `TypedResults`. The return type then documents the response.
- Write the complete path on each route. A group prefix would put `/orders/` into the logs and metrics of the collection.
- Take a `CancellationToken` in every handler, and pass it on. The deadline works only through it.

### Request Validation

`AddValidation()` checks the attributes of the wire type before the handler runs.

```csharp
[Required(ErrorMessage = "required: Send the quantity.")]
[Range(1, Order.MaxQuantity, ErrorMessage = "out_of_range: The quantity must be from 1 to 1000.")]
public int? Quantity { get; init; }
```

- Start each message with a [field code](../../platform/http-contract.md#errors) and a colon. An attribute reports only a message, so the code must travel in it. A test checks every request type.
- Make a mandatory property nullable, with `[Required]`. With the C# `required` modifier, the serializer stops first and the response names no field.
- Keep request types `public`. The validation generator ignores an internal type without a warning.
- Give the validation attributes to wire types only. A business rule belongs in Core.

### Error Responses

WARNING: The framework answers a binding failure with a text that names your types, for example `JSON deserialization for type 'Orders.Api.Contracts...'`. Two settings are necessary to prevent it.

```csharp
builder.Services.AddSingleton<IProblemDetailsWriter, ProblemWriter>();
builder.Services.AddProblemDetails();
builder.Services.AddExceptionHandler<ProblemExceptionHandler>();
builder.Services.Configure<RouteHandlerOptions>(options => options.ThrowOnBadRequest = true);
```

- `ProblemWriter` writes every error body: endpoint results, validation, unmatched routes and exceptions. It replaces the text of the framework.
- `ThrowOnBadRequest` sends binding failures to `ProblemExceptionHandler`, which translates them to field codes.
- `ProblemKinds` holds every code with its status, title and text. Add a domain code there.
- Core throws a typed exception. `ProblemExceptionHandler` is the only place that maps it ([errors-and-logging.md](../foundations/errors-and-logging.md)).
- Log an exception that you map to a 5xx. The framework logs only the ones that no handler accepts.

### Middleware Order

`Program.cs` sets the [platform order](../../platform/http-contract.md#middleware-order):

```csharp
app.UseMiddleware<RequestIdMiddleware>();
app.UseMiddleware<SecurityHeadersMiddleware>();
app.UseMiddleware<AccessLogMiddleware>();
app.UseExceptionHandler();
app.UseStatusCodePages();
app.UseRouting();
app.UseRequestTimeouts();
app.UseAuthentication();
app.UseRateLimiter();
app.UseAuthorization();
```

- Set response headers in `Response.OnStarting`. `UseExceptionHandler` clears headers that were set before.
- Put the rate limiter after authentication, so that it can use the caller as the key. Put it before authorization, so that denied requests count too.
- Kestrel applies the body limit when a component reads the body.
- Add `UseForwardedHeaders` with the known proxies when a proxy sits in front. Never trust the headers from other addresses.

### Rate Limiting

- Use the built-in limiter with one bucket for each tenant and subject, and for each address when the caller is anonymous.
- Set `RejectionStatusCode` to 429 and send `Retry-After`. The defaults are 503 and no header.
- The limiter counts in one process. Divide the limit by the number of replicas, or limit at the gateway.

### List Endpoints And Pagination

Use a keyset query with a unique last sort key ([database.md](database.md)). Encode the position as an opaque cursor. `OrderCursor` shows both. The envelope and the page sizes are in the [HTTP contract](../../platform/http-contract.md#lists).

### Idempotent Writes

Follow [add-idempotent-write.md](../recipes/add-idempotent-write.md). `PUT` and `DELETE` need no key, because `expectedVersion` and the resource state protect them.

### OpenAPI

- Generate the document with `AddOpenApi` as version 3.1. Commit it as `api/openapi.json`. A test compares both.
- After an intended change, run the tests with `UPDATE_GOLDEN=1` and review the diff. CI also compares it with the base branch and fails on a breaking change.
- XML comments of wire types become public descriptions. Write them for the client.
- Describe what the generator cannot see in a transformer: custom converters, the bearer scheme and required headers.

### Health Endpoints

```csharp
routes.MapHealthChecks("/livez", new HealthCheckOptions { Predicate = _ => false })
    .AllowAnonymous()
    .DisableHttpMetrics();
```

WARNING: Without `AllowAnonymous`, the fallback policy answers 401 and the platform restarts the pod.

- `/readyz` runs the checks with the tag `ready`: the drain gate, the database and the first fetch of the signing keys.
- Register each check with a timeout. The [probe rules](../../platform/operations.md#probes) set the values.

### Graceful Shutdown And Drain

`DrainGate` implements `IHostedLifecycleService`. The host calls `StoppingAsync` before it stops the listener, so readiness can fail while requests still succeed. Set `HostOptions.ShutdownTimeout` to the drain delay plus the time for accepted requests. The [deadlines](../../platform/operations.md#deadlines) set both.

### Transport Security

- Terminate TLS at the edge or in the mesh. Kestrel then listens on plain HTTP inside the pod.
- When the service terminates TLS itself, load the certificate from configuration and stop the start when it does not load. Add `UseHsts` only in that case.

### CORS

Add no CORS middleware for a service without browser clients. A browser application uses a [backend-for-frontend](../../platform/security.md#browsers). When CORS is necessary, name each origin in configuration, and put `UseCors` before `UseAuthentication`.

## Common Mistakes And Forbidden Patterns

- An endpoint that queries the `DbContext`.
- A domain type on the wire.
- A side effect, a metric or an audit record inside the operation of the idempotency runner. A retried transaction repeats it.
- A second error format, or `detail` text from an exception.
- `JsonStringEnumConverter` for a published enum. It also accepts numbers and any letter case.
- JSON options on the source-generated context only. The framework uses its own options, so apply the rules there too (`OrdersJsonContext.Apply`).
- A rate limit on the probes.

## Verification And Proof

- Test through `WebApplicationFactory<Program>`, with raw JSON in the requests.
- Use a real Kestrel listener (`UseKestrel`) for the body limit and the drain. The test server has neither.
- Compare an error, a validation error and a list with the [platform fixtures](../../platform/fixtures/README.md).
- Test an unmatched route, a wrong method, malformed JSON, an unhandled error and a timeout. Each has a request ID, the security headers and no type name.
- Run `pwsh ./verify.ps1` — restore (locked), format-check, build (warnings-as-errors), test, audit.
