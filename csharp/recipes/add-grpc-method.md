# Recipe: Add gRPC Method

Use this to add or change one RPC. [grpc-services.md](../services/grpc-services.md) has the rules.

## Files To Touch

- `api/orders/v1/orders.proto`
- `src/Orders.Grpc.Core/` — the use case
- `src/Orders.Grpc.Api/Grpc/OrdersGrpcService.cs`
- `src/Orders.Grpc.Api/Grpc/GrpcErrorMapping.cs`, for a new error
- `tests/Orders.Grpc.UnitTests/`
- the `.csproj` with `<Protobuf>`, for a new proto file only

## Steps

1. Add the RPC and its messages. Give each field a new number. Reserve the number and the name of a field that you remove.
2. Build. `Grpc.Tools` generates the stubs into `obj/`.
3. Write the use case in Core. Its first parameter is `CallerPrincipal`, and it checks the role and the tenant.
4. Override the method. Run the call through `RpcDeadlineGuard`, map the request, call one use case, map the result.
5. Map a new domain exception in `GrpcErrorMapping`. For a wrong field, throw the exception with the list of violations. The interceptor sends `BadRequest`.
6. Write an audit record for a change.

## Invariants To Preserve

- The change is additive, or the package has a new version.
- No generated type in Core.
- The fallback policy protects the method. Do not add `AllowAnonymous`.
- The token of the guard goes to Core, so a call without a deadline also ends.

## Proof

- Without a token: `UNAUTHENTICATED`. Without the role: `PERMISSION_DENIED`. For another tenant: `NOT_FOUND`.
- A wrong field gives `INVALID_ARGUMENT` with the field in `BadRequest`.
- An unknown exception gives `INTERNAL` without its text.
- `buf breaking` passes in CI.
- One call with `grpcurl` against the running service.
- `pwsh ./verify.ps1`
