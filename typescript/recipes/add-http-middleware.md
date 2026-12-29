# Recipe: Add HTTP Middleware

Use this for a Fastify hook, plugin or decorator. The [HTTP contract](../../platform/http-contract.md#middleware-order) owns the order. Rules: [HTTP services](../services/http-services.md).

## Files To Touch

- `src/api/plugins/<name>.ts` and its test; `src/api/app.ts` for the registration
- a small port in `src/core/`, only when the policy needs one
- configuration and runbook

## Steps

1. Choose the hook and the scope: application, plugin or route. Use the narrowest scope.
2. Write a Fastify plugin. Await its registration before the routes that need it. Document what must run before and after it.
3. Parse a header, a token or an option. Then attach the typed value.
4. Give the decorator a unique name. Put the type augmentation in one file.
5. Handle an asynchronous failure. Fastify does not see a rejected promise inside a callback.

```bash
npm test -- src/api/plugins/<name>.test.ts
npm run verify
```

## Invariants To Preserve

- One plugin has one job. Authentication, authorization, request ID and logging stay separate.
- A hook does bounded work and passes the signal.
- The plugin never turns an internal failure into a success.

## Proof

- Tests cover a route inside the scope, a route outside it, a failure and the order.
- A missing token gives 401. A missing role gives 403.
- The decorator exists at run time, not only in the type.
- One safe log record appears, with redaction.
- `npm run verify` is green.
