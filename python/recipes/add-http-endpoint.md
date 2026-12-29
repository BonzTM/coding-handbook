# Recipe: Add HTTP Endpoint

Use this to add or change a route. [The HTTP contract](../../platform/http-contract.md) owns the shapes and status codes.

## Files To Touch

- `src/<app>/core/` for the use case
- `src/<app>/api/http/dto.py` and `<resource>.py`
- `src/<app>/main.py` to include a new router
- `api/openapi.json`, through `make openapi`
- `tests/unit/core/` and `tests/unit/api/http/`

## Steps

1. Write the use case. It takes the `Principal`, checks the role and filters by tenant.
2. Add the wire models. A request model inherits from `RequestModel` and bounds every value. Use [`Identifier`, `Instant` and `strict=False`](../foundations/serialization.md#one-model-for-each-direction) for values that JSON sends as text.
3. Add the route with an `operation_id` and a response model. Take the caller from `Caller`.
4. For a `POST` that creates something, follow [add idempotent write](add-idempotent-write.md).
5. For a list, use a cursor and the shared page parameters. Copy `list_orders`.
6. Map each new core exception in `_DOMAIN_PROBLEMS`.
7. Run `make openapi`. Review the diff as a contract change.

## Invariants To Preserve

- The route contains no business rule, query or outbound call.
- Every failure is a problem body with a shared or domain `code`.
- Metric and log fields use the route template.

## Proof

```bash
uv run pytest tests/unit/api/http -k '<resource>'
make verify
```

Assert the exact success body, each validation code, the 403 and the 404 of another tenant.
