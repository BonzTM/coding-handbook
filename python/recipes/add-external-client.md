# Recipe: Add External Client

Use this for a new outbound HTTP dependency. Copy [`clients/catalog.py`](../reference/exampleservice/src/exampleservice/clients/catalog.py).

## Files To Touch

- a `Protocol` in `src/<app>/core/ports.py`
- `src/<app>/clients/<dependency>.py`
- `src/<app>/config.py` and `src/<app>/main.py`
- `tests/unit/clients/`

## Steps

1. Define the port in domain terms. Return core values.
2. Create one `httpx2.AsyncClient` in `main.py` with a base URL, a connection limit and [the attempt timeout](../../platform/operations.md#deadlines). Close it in the lifespan.
3. Read the body with `get_bounded()`.
4. Enter the total timeout first, then the semaphore, then the attempts.
5. Retry only an idempotent call, and only 429, 502, 503, 504 or a transport error.
6. Parse with a tolerant model. An enum in it has [a member for unknown values](../foundations/serialization.md#unknown-enum-values). Map every failure to `DependencyUnavailableError` or a domain error.
7. Call `telemetry.instrument_client()`, and wrap the logical call in `DependencyMetrics.measure()`.
8. For another service of the suite, get a client-credentials token as in [service-to-service](../../platform/security.md#service-to-service). Do not store a static token. The reference shows only a vendor API key.

## Invariants To Preserve

- The host comes from settings. A caller never chooses it. Redirects stay off.
- A value in a path is quoted, and `.` or `..` cannot be a value.
- The total is shorter than the request deadline.

## Proof

```bash
uv run pytest tests/unit/clients -k '<dependency>'
```

Use `httpx2.MockTransport` with an injected clock and sleep. Prove retry, exhaustion, `Retry-After`, a permanent status, a malformed body, an unknown enum value, an oversized body and a full semaphore. Prove that a failure writes no response value or credential to the log, as `test_catalog.py` does.
