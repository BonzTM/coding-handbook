# HTTP Services

HTTP defaults for services with predictable handlers, bounded requests, and one error shape. The working example is [../reference/exampleservice/](../reference/exampleservice/).

## Default Approach

- Use `axum`. It is maintained by the Tokio project, uses ordinary functions as handlers, and shares middleware with the `tower` ecosystem.
- Keep HTTP types in `service/src/http`. `core` never sees a request, a status code, or a JSON type.
- Treat a handler as a translator: decode, call one use case, encode.

### Layout

```text
http/
  mod.rs            # router, layer order, AppState
  widgets.rs        # one file per resource: wire types and handlers
  error.rs          # error type, body, and the layer that renders and logs
  observe.rs        # request id, span, access log, latency
  authenticate.rs   # resolves the caller
  audit.rs          # records denied requests and writes
  probes.rs         # /livez, /readyz, /metrics
  server.rs         # accepts connections with limits
```

### Handlers

```rust
pub(crate) async fn get_one<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Extension(caller): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Json<WidgetResponse>, ApiError> {
    let id = WidgetId::parse(&id).map_err(ValidationError::from)?;
    let widget = state.widgets.get(&caller, &id).await?;
    Ok(Json(widget.into()))
}
```

- Return `Result<_, ApiError>`. `?` converts each `core` error through one `From` implementation.
- Wrap extractors whose default rejection is plain text, so every failure uses the same body. See `ApiJson` in [`widgets.rs`](../reference/exampleservice/crates/service/src/http/widgets.rs).
- Pass the caller to the use case as the first argument. `core` authorizes it. No route can skip the check.
- Write path parameters as `{id}`. The older `:id` form panics at startup in `axum` 0.8.
- If a handler does not compile and the message is unclear, add `#[axum::debug_handler]` while you work.

### Layer Order

Each request passes through these layers in order:

1. **Observe** creates the request id and span. It records the log line and latency, even if the client disconnects.
2. **Render** turns every failure into the error body and logs it once.
3. **Catch panic** turns a panic into an opaque 500.
4. **Timeout** ends a request that takes too long.
5. **Body limit** rejects an oversized body.
6. **Authenticate** resolves the caller.
7. **Audit** records denied requests and writes.

In `axum`, the last `.layer(...)` call is the outermost layer. The code therefore lists them in the opposite order. `route_layer` applies only to matched routes, so an unknown path returns 404 and not 401.

### Server Limits

WARNING: `axum::serve` gives hyper no timer. Hyper's 30-second limit on receiving request headers never fires without one. A client can hold a connection open for hours by sending one byte at a time.

Use [`server.rs`](../reference/exampleservice/crates/service/src/http/server.rs) on any port that clients reach. It adds a header timeout, an idle timeout, and a connection limit. `axum::serve` is acceptable for a port that only the platform reaches, such as probes.

WARNING: hyper has one timer for a slow request head and for an idle connection. A short limit then closes connections that the proxy is about to reuse, and the client gets a 502. [`head_timer.rs`](../reference/exampleservice/crates/service/src/http/head_timer.rs) separates the two. Keep the idle timeout above the one of the proxy. [Deadlines](../../platform/operations.md#deadlines) has the values.

Serve HTTP/1.1 only. An HTTP/2 client that answers pings keeps an idle connection for ever, so a few clients can use up the connection limit. The proxy speaks HTTP/2 to clients.

These limits do not cover a client that stops reading its response. `hyper` has no timeout for writes, so that client keeps its connection. Put a reverse proxy or load balancer in front of a service that the internet reaches.

| Limit | Setting | Protects against |
|---|---|---|
| header timeout | `HTTP_HEADER_TIMEOUT` | slow clients that hold connections |
| idle timeout | `HTTP_IDLE_TIMEOUT` | connections that nobody uses |
| request timeout | `HTTP_REQUEST_TIMEOUT` | slow handlers and slow bodies |
| body size | `HTTP_MAX_BODY_BYTES` | memory use |
| connections | `HTTP_MAX_CONNECTIONS` | file descriptor exhaustion |

Give a streaming or upload route its own limits with a separate router.

### Status Codes And Error Codes

| Situation | Status | `code` |
|---|---|---|
| malformed JSON or query | 400 | `invalid_argument` |
| invalid fields | 400 | `validation_failed` |
| no valid token | 401, with `WWW-Authenticate: Bearer` | `unauthenticated` |
| missing role | 403 | `forbidden` |
| absent, or owned by another tenant | 404 | `widget_not_found` |
| duplicate, or a retry while the first request runs | 409 | `widget_already_exists`, `request_in_progress` |
| idempotency key used for other input | 422 | `idempotency_key_reused` |
| storage failure or timeout | 503 | `unavailable` |
| bug | 500 | `internal` |

The body is defined in [../foundations/serialization.md](../foundations/serialization.md#error-responses).

### Lists

Paginate every list from the first version.

- Use a cursor over a stable order: `(created_at, id)`. An offset skips or repeats rows while data changes.
- Clamp the page size on the server. Do not reject a large one.
- Fetch one row more than the page size to learn whether another page exists. Do not count the table.
- Treat the cursor as untrusted input. Decode it into a type and return 400 when it is invalid. Reject values that the database cannot represent, or an edited cursor becomes a 503.
- Leave `next_cursor` out on the last page.

### Safe Retries

A `POST` that creates something requires an `Idempotency-Key` header. Follow [../recipes/add-idempotent-write.md](../recipes/add-idempotent-write.md).

### Transport Security

The platform edge or a mesh terminates TLS by default. The service listens in plaintext inside that boundary. If the service itself faces the network, terminate TLS in the process with `rustls` and fail at startup when a certificate cannot be loaded. [../reference/examplegrpc/](../reference/examplegrpc/) shows that pattern.

### CORS

Add no CORS layer unless a browser on another origin calls the API. Then use `tower_http::cors::CorsLayer` with an explicit list of origins from configuration. Never combine a wildcard or a reflected origin with credentials.

### OpenAPI

Publish a specification when clients outside the team need one. `utoipa` derives it from the wire types. Commit the generated file and fail CI when it changes without review. Without outside clients, the exact-text response tests are enough.

## Common Mistakes And Forbidden Patterns

- SQL or a business rule in a handler.
- `unwrap()` on an extractor or header.
- A raw request path or method token used as a metric label. Clients can invent both.
- Logging request bodies or the `Authorization` header.
- `spawn` in a handler for work that must finish. Use the outbox.
- `CorsLayer::permissive()` in production.
- `/metrics` reachable from the internet. Block it at the ingress or give it its own port.
- A readiness probe that returns 200 while the database is down.

## Verification And Proof

- Router tests cover success, each failure mapping, and exact response text.
- Socket tests prove the header timeout, the reuse of an idle connection, the connection limit, and draining.
- A test proves that a timeout, a panic, and a storage failure return opaque bodies with a request id.
- A test proves that one tenant cannot read another tenant's data.

## Where To Go Next

- Adding a route: [../recipes/add-http-endpoint.md](../recipes/add-http-endpoint.md)
- Pages for browsers: [web-apps.md](web-apps.md)
- Overload behavior: [../operations/resilience.md](../operations/resilience.md)
