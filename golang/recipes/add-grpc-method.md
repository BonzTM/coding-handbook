# Recipe: Add gRPC Method

Use this when a feature adds or changes one method. Rules: [grpc-services.md](../services/grpc-services.md). Example: [examplegrpc](../reference/examplegrpc/internal/api/grpc/).

## Files To Touch

- `api/<domain>/v1/*.proto` and the generated stubs
- `internal/core/` for the use case
- `internal/api/grpc/server.go`, and `errors.go` for a new error
- the tests

## Steps

1. Add the method with its own request and response message. Never reuse a field number.
2. Run `make gen`.
3. Write the use case. Start it with `core.Authorize(ctx, role)`.
4. Write the method: read the request, call the use case, build the response, and pass an error to `s.fail`.
5. Map a new domain error in `errors.go`.
6. For a stream, check `ctx.Done()` in the loop, and decide on its deadline. A stream that stays open until the client leaves must also end before the graceful stop, like `Watch` in `health.go`.

## Invariants

- No interceptor change is necessary. The layers cover unary calls and streams.
- No generated type in `internal/core`.
- No tenant and no server-side identifier in the request.

## Proof

- Tests over the in-memory connection: success, each error code, a call without a token.
- `make verify`
- `make api-breaking BASE=origin/main`
