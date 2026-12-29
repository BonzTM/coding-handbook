# Recipe: Add HTTP Middleware

Use this for behavior of the request envelope that every route needs. Use a FastAPI dependency for behavior of one route.

## Files To Touch

- `src/<app>/api/http/middleware.py`
- the `middleware=` list in `src/<app>/main.py`
- `tests/unit/api/http/`

## Steps

1. Find the position in [the shared order](../../platform/http-contract.md#middleware-order). If the order has no place for it, propose a platform change first.
2. Subclass `_HttpMiddleware` and write `handle()`. Pass its settings and dependencies through the constructor.
3. Answer a rejection with `problem_response(...)`. Do not raise.
4. Decide what probes do. Most middleware lets them pass.
5. Count or wrap the stream. Never collect a whole body.

## Invariants To Preserve

- An error at any layer keeps its request ID, security headers, access record and metric.
- State of one request stays in its scope or a context variable that is reset.
- No middleware calls a repository.

## Proof

```bash
uv run pytest tests/unit/api/http
```

Test the rejection, the pass-through, the probes and the position relative to authentication.
