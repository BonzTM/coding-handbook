# Recipe: Add HTTP Endpoint

Use this when a feature adds or changes one route. Rules: [http-services.md](../services/http-services.md) and the [HTTP contract](../../platform/http-contract.md). Example: [exampleservice](../reference/exampleservice/internal/api/http/).

## Files To Touch

- `api/openapi.yaml`
- `internal/core/` for the use case
- `internal/db/` when the use case needs data
- `internal/api/http/handlers.go`, `server.go`, and `problem.go` for a new error
- the tests of each package

## Steps

1. Describe the route in `api/openapi.yaml`: inputs, outputs and every error status.
2. Write the use case. Start it with `core.Authorize(ctx, role)`. Pass the tenant to every query.
3. Write a failing test of the complete chain for one success and for each error.
4. Write the handler: decode, call the use case, respond.
5. Register the route in `routes()` with its role. Wrap a create in `s.idempotent`.
6. Map a new domain error in `problem.go`.
7. For a list, use the cursor and the page limits of the reference.

## Invariants

- The handler has no rule and no SQL.
- The access record, the metric and the problem shape come from the chain. Do not add your own.
- A resource of another tenant is a 404.

## Proof

- The tests validate each response against the contract.
- `make verify`, and `make integration` for a new query.
- `make api-breaking BASE=origin/main`.
