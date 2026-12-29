# Recipe: Add HTTP Middleware

Use this for a concern that applies to many routes. The order belongs to [http-services.md](../services/http-services.md#middleware-order).

## Files To Touch

- `src/Orders.Api/Middleware/<Name>Middleware.cs`
- `src/Orders.Api/Program.cs`
- the options class and `appsettings.json`, if it has a setting ([add-config-key.md](add-config-key.md))
- `tests/Orders.UnitTests/Transport/`

## Steps

1. Choose the mechanism:

   | Need | Use |
   |---|---|
   | every response, including 404 and 401 | middleware |
   | the bound arguments of some endpoints | an `IEndpointFilter` on the group |
   | who may call | an authorization policy, never middleware |

2. Write a class with `RequestDelegate next` in the constructor and one `InvokeAsync(HttpContext context)`. Take a scoped service as a parameter of `InvokeAsync`, because the class is a singleton.
3. Pass a value to later code through a typed feature: `context.Features.Set<IMyFeature>(...)`. For the request ID, use `HttpContext.TraceIdentifier`. Do not use a static, an `AsyncLocal` or a string key in `HttpContext.Items`.
4. Put it at its place in `Program.cs`. The first registration is the outermost one.
5. Set response headers in `context.Response.OnStarting`. The exception handler clears earlier ones.
6. To reject a request, call `ProblemWriter.WriteAsync` with a `ProblemKind`, and do not call `next`.
7. Skip the probes when the concern costs time or writes a record. They carry `IDisableHttpMetricsMetadata`.

## Invariants To Preserve

- The fallback policy protects every endpoint. A probe opts out with `AllowAnonymous`. Do not move authentication to a route group, because a new route outside the group would be open.
- The request ID, the security headers and the access log stay outside the exception handler and authentication. A rejected request therefore has all three.
- Middleware holds no business rule, and it does not call a use case.
- It runs for every request. Do not buffer the body and do not capture large state.
- An attribute of a metric or a log field has few values: the route, not the path.

## Proof

- A test through `WebApplicationFactory<Program>` for a success, a rejected request and an unmatched route.
- A unit test with a fake `RequestDelegate` shows that a rejected request does not call `next`.
- An error response still has the request ID and the security headers.
- `/livez` and `/readyz` still answer without a token.
- `pwsh ./verify.ps1`
