# HTTP Services

FastAPI service structure for [the shared HTTP contract](../../platform/http-contract.md).

## Default Approach

Copy [the reference](../reference/exampleservice/). This page explains the parts that are easy to get wrong.

### Layout

```text
src/<app>/api/http/
  middleware.py   # the request envelope, in contract order
  problems.py     # every error body
  health.py       # /livez and /readyz
  dto.py          # wire models and cursors
  <resource>.py   # build_<resource>_router(use_case)
```

`main.py` creates the use cases and passes them to the router builders, not to `Depends`. See [ADR 0004](../decisions/0004-router-builders.md). A router imports no database, client or broker module.

### Middleware

The contract fixes [the order](../../platform/http-contract.md#middleware-order). `build_http_app()` lists it from outside to inside in the `middleware=` argument. Write plain ASGI classes.

WARNING: Four built-in mechanisms answer outside this stack, in plain text or without a request ID. Do not use them.

| Do not use | Use |
|---|---|
| `exception_handler(Exception)` | `RecoveryMiddleware` |
| `FastAPI(max_body_size=...)` | `BodyLimitMiddleware` |
| uvicorn `limit_concurrency` | `AdmissionMiddleware` |
| uvicorn access log | `AccessLogMiddleware` |

### Authentication

`AuthenticationMiddleware` runs before FastAPI reads the body, and it covers every path except the probes. A dependency would run after body parsing and only on routes that name it. The use case checks the role. See [add authentication](../recipes/add-authentication.md).

A WebSocket scope passes this middleware. A WebSocket route must authenticate the handshake itself.

### Router

A route does four things: receive validated values and the caller, build core values, call one use case, map the result. Give each operation a stable `operation_id` and a response model.

### Errors

- Core exceptions map to a `Problem` in one table.
- `RequestValidationError` is 400, not the 422 that FastAPI uses.
- Declare `responses={"default": ...}`, so that OpenAPI does not promise a 422.

### Deadline

`DeadlineMiddleware` gives a request its overall limit with `asyncio.timeout()`. Give each outbound client a smaller total, so that a dead dependency becomes 503 and not 504.

### Disconnect

uvicorn lets a request run on after the client leaves. `DisconnectMiddleware` cancels it, and the access log records [status 499](../../platform/http-contract.md#errors). A transaction in progress rolls back, so a retry with the same key can succeed.

### Idempotent Writes

`build_claim()` makes the claim: tenant, subject, operation, key, and a hash of the path values, the query and the parsed command. The repository does the claim, the change and the stored response in one transaction. See [add idempotent write](../recipes/add-idempotent-write.md).

### Browser Callers, TLS And Edge Limits

- [CORS is off](../../platform/security.md#browsers). If a browser on another origin is part of the contract, add `CORSMiddleware` directly inside `EnvelopeMiddleware`, with exact origins, methods and headers. Test an allowed and a refused origin.
- The HTTPS edge sets HSTS. An internal plain listener does not claim it.
- Audit records need the real client address. Set `HTTP_TRUSTED_PROXIES` to the addresses of the gateway. uvicorn then reads `X-Forwarded-For` from them only. Settings refuse `*`, because any caller could then choose the address.
- The gateway limits headers, connections and coarse request rates. The service still limits bodies, lists and fan-out.

### Streams And Uploads

A streamed response needs its own time limit and must stop when the client disconnects. Write an upload to a temporary file and publish it only after the last byte. Give each such route its own body limit.

### OpenAPI

The service does not serve its document. `make openapi` writes `api/openapi.json`. A test fails when it is stale, and CI compares it with the base branch.

### Process

- `server.py` subclasses `uvicorn.Server` to fail readiness first. `timeout_lame_duck` keeps the listener open for the drain delay.
- The lifespan closes resources after requests finish. It runs last in uvicorn, so it cannot announce the drain.
- One process runs in one container. The platform adds replicas.
- `HTTP_KEEP_ALIVE_SECONDS` must be longer than [the idle timeout of the proxy](../../platform/operations.md#deadlines). uvicorn's own default of 5 seconds is too short.
- uvicorn can restart a process after a number of requests. Use that only for a known leak in a dependency, with an owner and an end date.

## Common Mistakes And Forbidden Patterns

- A module-level app, or I/O on import.
- A FastAPI type, a wire model or a request object in `core`.
- Exception text or a Pydantic error in a body.
- A request ID from a caller that is used without a check, or as a metric attribute.
- `BackgroundTasks` for work that must not be lost. Use an outbox.
- A client or engine for each request.
- `BaseHTTPMiddleware` around a streaming response.
- An endpoint that returns a list without a page limit.

## Verification And Proof

```bash
uv run pytest tests/unit/api/http tests/unit/test_server.py
make verify
```

Test what [the contract](../../platform/http-contract.md#verification-and-proof) lists. For a new route, add its success shape, its validation failures, the 403 and the 404 of another tenant.

Related: [add HTTP endpoint](../recipes/add-http-endpoint.md), [serialization](../foundations/serialization.md), [resilience](../operations/resilience.md).
