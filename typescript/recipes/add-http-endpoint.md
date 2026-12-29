# Recipe: Add HTTP Endpoint

Use this when you add or change one route. Rules: [HTTP services](../services/http-services.md) and the [HTTP contract](../../platform/http-contract.md). Copy the pattern of [widgets-routes.ts](../reference/exampleservice/src/api/widgets-routes.ts).

## Files To Touch

- `src/api/<feature>-routes.ts` and its test; the schemas in `src/api/schemas.ts`
- `src/core/<feature>-service.ts` and its test
- `src/api/app.ts` for the registration; `api/openapi.yaml`

## Steps

1. Write schemas for the path, query, headers, body and every response. Requests are strict. Responses are not.
2. Write the use case. It authorizes the principal and takes the tenant from it.
3. Write the handler: map the input, call the use case, map the result.
4. Pass `request.cancellation` through every I/O call. Do not use Fastify's `request.signal`. See [cancellation](../services/http-services.md#cancellation-and-deadline).
5. Add a code to the problem table for each new failure. See the [HTTP contract](../../platform/http-contract.md#errors).
6. Register the route in the right plugin, after the hooks that it needs.
7. For a create, follow [add-idempotent-write.md](add-idempotent-write.md).
8. Regenerate `api/openapi.yaml` with `npm test -- src/api/openapi.test.ts -u`. Review the diff.

```bash
npm test -- src/api
npm run verify
```

## Invariants To Preserve

- The handler has no SQL and no business rule. Core has no Fastify type and no row type.
- The body, the page, the fan-out, the time and the response are bounded.

## Proof

- `app.inject()` tests cover success, malformed input, a missing token, a denied role, another tenant and each mapped failure. Every documented status has a test.
- A core test proves the rule without Fastify or PostgreSQL.
- A smoke test proves the registration in the real application.
- `npm run verify` is green.
