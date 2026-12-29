# Recipe: Add HTTP Middleware

Use this when a concern applies to many routes. The order of the layers is in the [HTTP contract](../../platform/http-contract.md#middleware-order). Example: [middleware.go](../reference/exampleservice/internal/api/http/middleware.go).

## Files To Touch

- `internal/api/http/middleware.go`
- `internal/api/http/server.go`: the list in `handler()`
- `internal/config/` for a new setting
- the tests of the chain

## Steps

1. Write a function `func(http.Handler) http.Handler`. When it needs a dependency, make it a method of `Server`.
2. Add it to the list in `handler()`. The list goes from outside to inside. For one route, add it in `routes()`.
3. To refuse a request, call `s.fail` and return. Do not call `next`.
4. To pass a value on, put it in the context behind an unexported key.
5. If you wrap `http.ResponseWriter`, add an `Unwrap` method.

## Invariants

- No rule of the domain.
- The probes are outside the chain.
- Nothing reads the body before the body limit.
- A refusal has a request ID, an access record and a metric.

## Proof

- One test for the effect and one for the refusal, through the complete chain.
- One test that a panic after the new layer still gives a problem document.
- `make verify`
