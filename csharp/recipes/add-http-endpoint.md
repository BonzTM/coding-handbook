# Recipe: Add HTTP Endpoint

Use this to add or change one HTTP route. The rules are in [http-services.md](../services/http-services.md). Copy the code from [exampleservice](../reference/exampleservice/README.md).

## Files To Touch

- `src/Orders.Core/<Feature>/` — the use case
- `src/Orders.Api/Contracts/` — the wire types and `OrdersJsonContext`
- `src/Orders.Api/Endpoints/<Feature>Endpoints.cs`
- `src/Orders.Api/Errors/ProblemKind.cs` — for a new domain code
- `api/openapi.json`
- `tests/Orders.UnitTests/`

## Steps

1. Write the use case. Its first parameter is `CallerPrincipal`. Check the role there, and filter by the tenant.
2. Write the wire types. Give each validation message a [field code](../services/http-services.md#request-validation). Register the types in `OrdersJsonContext`.
3. Write the handler: bind, call the use case, map the result. Return `TypedResults`.
4. Map the route with its complete path, a name and an authorization policy. List its error statuses with `WithProblems`.
5. For a new domain failure, throw a typed exception in Core. Add a problem kind and one line in `ProblemExceptionHandler`.
6. For a `POST` that creates something, follow [add-idempotent-write.md](add-idempotent-write.md). For an update, take `expectedVersion`.
7. Write an audit record for each change. Add a metric only for a business event ([add-metric.md](add-metric.md)), because the framework already measures each request.
8. Run the tests with `UPDATE_GOLDEN=1`. Review the diff of `api/openapi.json`.

## Invariants To Preserve

- The handler does not use the `DbContext`.
- The `CancellationToken` goes to every call.
- No response names an internal type.
- A list has a page size limit and a cursor.

## Proof

- One test for the success, each domain failure and each invalid field.
- A caller without the role gets 403. A caller of another tenant gets 404.
- One request against the running service, and its access record in the log.
- `pwsh ./verify.ps1`, and `-Integration` when the query is new
