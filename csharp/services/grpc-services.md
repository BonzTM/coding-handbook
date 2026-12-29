# gRPC Services

How to build a gRPC service. [examplegrpc](../reference/examplegrpc/README.md) is the compiled version of this page. Tokens, deadlines, ports and logs follow the [platform](../../platform/README.md).

## Default Approach

- Use gRPC for calls between services that need a strict schema or streams. Use HTTP for browsers and public clients.
- The service translates and calls Core. No rule lives in a service method or in a generated type.
- The host is ASP.NET Core, with the same authentication, telemetry and shutdown as an HTTP service.

### Protocol Layout

```text
api/orders/v1/orders.proto            the contract
src/Orders.Grpc.Api/
  Grpc/OrdersGrpcService.cs
  Grpc/Interceptors/ExceptionMappingInterceptor.cs
  Middleware/RpcAccessLogMiddleware.cs
```

- The package and the folder have a version from the first day: `package orders.v1;`. It names the wire format. The release version says what shipped. A break needs `orders.v2`.
- Set `csharp_namespace` to the namespace of the host plus `V1`.
- Fields are `snake_case`, messages are `PascalCase`. An enum begins with `..._UNSPECIFIED = 0`.
- Never change or reuse a field number. Reserve the number and the name of a removed field.
- Write a message for the caller, not a copy of a table.

### Generated Code

```xml
<Protobuf Include="../../api/orders/v1/*.proto" ProtoRoot="../../api" GrpcServices="Server" />
```

- `Grpc.Tools` generates at build time with its own `protoc`. The code stays in `obj/`. Do not commit or edit it.
- One `ProtoRoot` for the repository.
- CI runs `buf lint` and `buf breaking` against the base branch. They check. They do not generate.

### Pipeline

```csharp
builder.Services.AddGrpc(options => options.Interceptors.Add<ExceptionMappingInterceptor>());

app.UseMiddleware<RequestIdMiddleware>();
app.UseMiddleware<RpcAccessLogMiddleware>();
app.UseMiddleware<ConcurrencyLimitMiddleware>();
app.UseAuthentication();
app.UseAuthorization();
app.MapGrpcService<OrdersGrpcService>();
app.MapGrpcHealthChecksService().AllowAnonymous();
```

- Authenticate with ASP.NET Core and its fallback policy ([security.md](../operations/security.md#authentication)). It covers all four call types, and every service that you map later.
- Write the access log in middleware outside authentication. A rejected call then has a record.
- Use an interceptor only to map exceptions. Tracing comes from the ASP.NET Core instrumentation.
- gRPC answers HTTP 200 for almost every failure, so `http.server.request.duration` shows no gRPC error. The .NET packages emit no gRPC metric. `RpcAccessLogMiddleware` therefore records [`rpc.server.call.duration`](../../platform/operations.md#metrics) with the method and the gRPC status. Build the objective for errors on it.

WARNING: The base `Interceptor` passes a call through when you do not override its call type. An interceptor for unary calls does nothing for the three stream types.

Override all four server handlers. [InterceptorCoverageTests](../reference/examplegrpc/tests/Orders.Grpc.UnitTests/Grpc/InterceptorCoverageTests.cs) lists them by reflection and fails when one is missing.

### Deadlines

- The client sets the deadline, and the framework enforces it. A client can also send none, so add the [server limit](../../platform/operations.md#deadlines) to every call. `RpcDeadlineGuard` in the reference combines both.
- Pass its token to Core and to every I/O call.
- Register a client for another service with `AddGrpcClient` and `EnableCallContextPropagation()`. The deadline then continues.

- The interceptor maps a cancellation that the client did not cause to `DEADLINE_EXCEEDED`.

### Limits

- `Server:MaxConcurrentCalls` limits the calls in progress. The next one gets `RESOURCE_EXHAUSTED` at once, before authentication. An open stream counts for its whole life.
- `Server:MaxConnections` limits the connections. Kestrel counts them for each port, so clients cannot lock out the probes.
- Health and the probes skip the limit for calls. Size both values with a load test.

### Health And Reflection

- `AddGrpcHealthChecks` uses every registered check, and `/readyz` only those with the tag `ready`. Give each check the tag, or the two answers differ. Without a registered check, gRPC health answers `UNKNOWN`.
- Health and reflection are anonymous, because the kubelet and `grpcurl` send no token.
- Map reflection only in Development. It publishes the complete schema.

### Error Details

A status with a text does not tell a client which field is wrong. Send a `google.rpc.BadRequest` with one `FieldViolation` for each field. `GrpcErrorMapping` in the reference builds it.

- Core throws a typed exception with the list of violations. The interceptor builds the detail. Core knows no `Google.Rpc` type.
- Use the standard types (`BadRequest`, `ErrorInfo`, `RetryInfo`), so that every client can read them with `GetRpcStatus()`. Do not invent one.
- An unknown exception becomes `INTERNAL` with a fixed text. The interceptor logs it once.
- A failure before the gRPC layer has an HTTP status. Clients read 401 as `UNAUTHENTICATED` and 503 as `UNAVAILABLE`.

### Transport Security

- gRPC listens on 9090 and the probes on 8080. HTTP/1.1 and HTTP/2 cannot share a port without TLS.
- Without a certificate, the listener is plaintext. The start fails outside Development and Test, unless `Tls:AllowPlaintext` says that a mesh encrypts the traffic.
- Configure the listener in code, from paths in the configuration. A pair that does not load stops the start. Never fall back to plaintext.
- Set TLS 1.2 as the minimum. CA5398 needs a suppression with a reason on that line.
- Services inside the cluster identify each other with mTLS, from the mesh or from the service. In the service, set `Tls:ClientCaPath`. The listener then requires a client certificate of that authority. A client CA without a server certificate stops the start.
- With mTLS from a mesh, do not terminate TLS again in the service.

## Common Mistakes And Forbidden Patterns

- Authentication, authorization or access logs in an interceptor.
- An interceptor that covers one call type.
- A generated type in Core.
- A validation error as a plain text.
- A call that ignores the deadline.
- A generated file in Git.

## Verification And Proof

- A call without a token fails for **each** call type, on a service without its own policy ([CallTypeSecurityTests](../reference/examplegrpc/tests/Orders.Grpc.UnitTests/Transport/CallTypeSecurityTests.cs)).
- Each mapped exception has a test for its status. A validation test decodes `BadRequest` and does not compare text.
- A call without a deadline, and one with a longer deadline, end at the server limit with `DEADLINE_EXCEEDED` ([LimitTests](../reference/examplegrpc/tests/Orders.Grpc.UnitTests/Transport/LimitTests.cs)).
- A call over the limit gets `RESOURCE_EXHAUSTED`, and health still answers.
- gRPC health and `/readyz` agree without signing keys, with them, and during the drain.
- A method that throws gives a measurement with the status `INTERNAL`.
- The start fails with a broken key pair, and with plaintext in Production. A client without a valid certificate is refused.
- With the running service:

  ```bash
  grpcurl -plaintext localhost:9090 grpc.health.v1.Health/Check
  grpcurl -plaintext -d '{"page_size": 10}' localhost:9090 orders.v1.OrdersService/ListOrders
  ```

- Run `pwsh ./verify.ps1`.
