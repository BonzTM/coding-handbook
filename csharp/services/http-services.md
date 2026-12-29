# HTTP Services

How to build an ASP.NET Core API. The wire format belongs to the [HTTP contract](../../platform/http-contract.md). [exampleservice](../reference/exampleservice/README.md) is the compiled version of this page.

## Default Approach

- Use Minimal APIs with route groups and `TypedResults`. MVC controllers need an ADR ([framework-selection.md](../decisions/framework-selection.md)).
- An endpoint binds, calls one use case in `Orders.Core` and maps the result. It holds no business rule.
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

- Give each resource one `Map<Resource>Endpoints` extension, and call it from `Program.cs`. A handler is a named method, not a lambda in `Program.cs`.
- Return `TypedResults`, and `Results<...>` for several outcomes. The compiler then checks the outcomes and OpenAPI lists them. `Results.Ok(...)` hides both.
- Put what all routes share on the group: tags, rate limit, common errors.
- Write the complete path on each route. A group prefix would put `/orders/` into the logs and metrics of the collection.
- Take a `CancellationToken` as the last parameter of every handler, and pass it on. The deadline only cancels this token, so a handler that ignores it has no deadline.

### Request Validation

`AddValidation()` checks the attributes of the wire type before the handler runs.

```csharp
[Required(ErrorMessage = "required: Send the quantity.")]
[Range(1, Order.MaxQuantity, ErrorMessage = "out_of_range: The quantity must be from 1 to 1000.")]
public int? Quantity { get; init; }
```

- Start each message with a [field code](../../platform/http-contract.md#errors) and a colon. An attribute reports only a message, so the code must travel in it. A test checks every request type.
- Make a mandatory property nullable, with `[Required]`. With the C# `required` modifier, the serializer stops first and the response names no field.
- Keep request types `public`. The validation generator ignores an internal type without a warning. The [.editorconfig](../templates/.editorconfig) turns CA1515 off in `Contracts/` for this reason.
- Validation covers form and range. A rule about state, stock or permission belongs in Core.
- Reject control characters in text. PostgreSQL refuses NUL, and the request would end as a 500.
- Turn validation off only with `.DisableValidation()` and a comment with the reason, for example a raw stream.

### Error Responses

WARNING: The framework answers a binding failure with a text that names your types, for example `JSON deserialization for type 'Orders.Api.Contracts...'`. The two registrations below prevent it.

```csharp
builder.Services.AddSingleton<IProblemDetailsWriter, ProblemWriter>();
builder.Services.AddProblemDetails();
builder.Services.AddExceptionHandler<ProblemExceptionHandler>();
builder.Services.Configure<RouteHandlerOptions>(options => options.ThrowOnBadRequest = true);
```

- `ProblemWriter` writes every error body: endpoint results, validation, unmatched routes and exceptions. It replaces the text of the framework.
- `ThrowOnBadRequest` sends binding failures to `ProblemExceptionHandler`, which translates them to field codes.
- `ProblemKinds` holds every code with its status, title and text. Add a domain code there.
- `ProblemExceptionHandler` is the only place that maps an exception ([errors-and-logging.md](../foundations/errors-and-logging.md)).

### Middleware Order

`Program.cs` sets the [platform order](../../platform/http-contract.md#middleware-order):

```csharp
app.UseTrustedProxies();
app.UseMiddleware<RequestIdMiddleware>();
app.UseMiddleware<SecurityHeadersMiddleware>();
app.UseMiddleware<AccessLogMiddleware>();
app.UseExceptionHandler();
app.UseStatusCodePages();
app.UseRouting();
app.UseMiddleware<ConcurrencyLimitMiddleware>();
app.UseRequestTimeouts();
app.UseAuthentication();
app.UseRateLimiter();
app.UseAuthorization();
```

- Set response headers in `Response.OnStarting`. `UseExceptionHandler` clears headers that were set before.
- The rate limiter runs after authentication, because the caller is its key. It runs before authorization, so that denied requests count too.
- The concurrency limit runs before authentication, because checking tokens is a part of the load. It lets the probes pass.

WARNING: `UseForwardedHeaders` with empty lists of proxies and networks trusts every caller, and `ASPNETCORE_FORWARDEDHEADERS_ENABLED=true` does the same. A caller can then choose its own address for the audit log and the rate limit.

- Set `TrustedProxies:Networks` when a proxy sits in front. The scheme and the client address then survive. `UseTrustedProxies` adds the middleware only for these networks. An entry for all addresses, or the variable above, stops the start.

### Limits

- `Server:RequestTimeout` and `Server:MaxRequestBodyBytes` set the [platform defaults](../../platform/http-contract.md#headers-and-limits). The default of Kestrel is 30 MB.
- `Server:KeepAliveTimeout` is 120 seconds, longer than the [idle timeout of the proxy](../../platform/operations.md#deadlines). A shorter one gives the client a 502 now and then.
- `Server:MaxConcurrentRequests` limits the requests in progress. The next one gets 503 `overloaded` with `Retry-After` at once. There is no queue, because waiting requests make every request slow. Size the value with a load test.
- For a route that is slow by design, use `WithRequestTimeout` with a named policy. For an upload, raise the body limit on that route only.

### Rate Limiting

- Use the built-in limiter with one bucket for each tenant and subject, or for each address when the caller is anonymous. One global bucket lets one noisy caller block all others.
- Set `RejectionStatusCode` to 429 and send `Retry-After`. The defaults are 503 and no header, so a client cannot see that it must slow down.
- Read the limits from configuration.
- The limiter counts in one process. Divide the limit by the number of replicas, or limit at the gateway.

### List Endpoints And Pagination

- Use a keyset query with a unique last sort key ([database.md](database.md)). Pages then neither overlap nor skip rows during writes.
- Encode the position as an opaque cursor, as `OrderCursor` does. The envelope and the page sizes are in the [HTTP contract](../../platform/http-contract.md#lists).
- Do not add a total count. It scans the table.

### Idempotent Writes

Follow [add-idempotent-write.md](../recipes/add-idempotent-write.md). `PUT` and `DELETE` need no key, because `expectedVersion` and the state of the resource protect them. Keep them idempotent.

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

- `/livez` runs no check. A dead database must not cause restarts.
- `/readyz` runs the checks with the tag `ready`: the drain gate, the database and the first fetch of the signing keys. Add every dependency that all requests need.
- Check the database with one query over a [connection of its own](../../platform/operations.md#probes). `DatabasePing` in the reference has a data source with one connection. In the pool of the requests, the check waits while all connections are in use, and a busy replica looks like a broken one. `CanConnectAsync` retries, so it needs up to a minute to say no.
- Register each check with a timeout. The [probe rules](../../platform/operations.md#probes) set the values.

### Graceful Shutdown And Drain

`DrainGate` fails readiness while the listener still accepts. [cancellation-and-async.md](../foundations/cancellation-and-async.md#graceful-shutdown-and-draining) explains the order, and [deployment.md](../operations/deployment.md#graceful-shutdown-and-termination) the settings.

### Transport Security

- Terminate TLS at the edge or in the mesh. Kestrel then listens on plain HTTP inside the pod. A second TLS layer in the service only adds certificates that must rotate.
- When the service must terminate TLS itself, read the certificate paths from configuration. No path means the plaintext listener of a workstation. A path that does not load stops the start. Never fall back to plaintext.
- Use `UseHsts` and `UseHttpsRedirection` only when the service terminates TLS.

### CORS

Add no CORS middleware for a service without browser clients. A browser application uses a [backend-for-frontend](../../platform/security.md#browsers). When CORS is necessary:

- Name each origin in configuration, in a named policy.
- Never use `AllowAnyOrigin`, and never `SetIsOriginAllowed(_ => true)` with credentials. Every website then acts as the user.
- Set `SetPreflightMaxAge`.
- Put `UseCors` after `UseRouting` and before `UseAuthentication`. A preflight request carries no credentials.

## Common Mistakes And Forbidden Patterns

- An endpoint that queries the `DbContext`.
- A domain type on the wire. Every refactoring in Core would then change the contract.
- A side effect, a metric or an audit record inside the operation of the idempotency runner. A retried transaction repeats it.
- A second error format, or `detail` text from an exception.
- `JsonStringEnumConverter` for a published enum ([serialization.md](../foundations/serialization.md#enums-as-strings-on-the-wire)).
- A request or response body in the log.
- A rate limit on the probes.

## Verification And Proof

- Test through `WebApplicationFactory<Program>`, with raw JSON in the requests.
- Use a real Kestrel listener (`UseKestrel`) for the body limit and the drain. The test server has neither.
- Compare an error, a validation error and a list with the [platform fixtures](../../platform/fixtures/README.md).
- Test an unmatched route, a wrong method, malformed JSON, an unhandled error and a timeout. Each has a request ID, the security headers and no type name.
- Test 401, 403 and 404 for the tokens in [security.md](../operations/security.md#verification-and-proof).
- Hold one request at a limit of one. The next one gets 503 `overloaded`, the probe still answers, and the first one completes.
- Send `X-Forwarded-For` from a trusted and from another address. Only the first changes the `source` of the audit record.
- Exhaust the rate limit. Confirm 429 with `Retry-After`, and that `/livez` still answers.
- Send one request to the running container.
- Run `pwsh ./verify.ps1` — restore (locked), format-check, build (warnings-as-errors), test, audit.
