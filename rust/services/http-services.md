# HTTP Services

How a Rust service implements the [HTTP contract](../../platform/http-contract.md). That page owns statuses, codes, JSON names, lists, idempotency, headers, and limits. The working example is [`exampleservice`](../reference/exampleservice/).

## Default Approach

- Use `axum`. The Tokio project maintains it, handlers are ordinary functions, and it shares middleware with `tower`.
- Keep HTTP types in `service/src/http`. `core` never sees a request, a status code, or a JSON type.
- Treat a handler as a translator: decode, call one use case, encode.

### Layout

```text
http/
  mod.rs            # router, layer order, AppState
  widgets.rs        # one file per resource: wire types and handlers
  body.rs           # JSON bodies and the path of a bad value
  error.rs          # problem documents; renders and logs
  observe.rs        # request id, span, access log, latency
  protect.rs        # security headers, limit of requests in progress
  authenticate.rs   # resolves the caller
  authorize.rs      # checks the role before the request is read
  audit.rs          # records denied requests and writes
  openapi.rs        # the published contract
  probes.rs         # /livez, /readyz
  server.rs         # accepts connections with limits
```

### Handlers

```rust
pub(crate) async fn get_one<S: WidgetStore>(
    State(state): State<AppState<S>>,
    Reader(caller): Reader,
    Path(id): Path<String>,
) -> Result<Json<WidgetResponse>, ApiError> {
    // No widget has a malformed id.
    let id = WidgetId::parse(&id).ok_or(WidgetError::NotFound)?;
    let widget = state.widgets.get(&caller, id).await?;
    Ok(Json(WidgetResponse::from(&widget)))
}
```

- Return `Result<_, ApiError>`. `?` converts each `core` error through one `From` implementation.
- Wrap extractors whose default rejection is plain text. See `ApiJson` in [`body.rs`](../reference/exampleservice/crates/service/src/http/body.rs).
- Take the caller from `Reader` or `Writer` in [`authorize.rs`](../reference/exampleservice/crates/service/src/http/authorize.rs), as the first extractor of the request. Extractors run in the order of the arguments, so a caller without the role gets 403 before the service reads its body. No other extractor gives the caller, so a route cannot forget the check.
- Pass the caller to the use case first. `core` checks the role again.
- Write path parameters as `{id}`. The older `:id` form panics at startup in `axum` 0.8.
- If a handler does not compile and the message is unclear, add `#[axum::debug_handler]` while you work.

### Layer Order

[`router`](../reference/exampleservice/crates/service/src/http/mod.rs) follows the [platform order](../../platform/http-contract.md#middleware-order). In `axum`, the last `.layer(...)` call is the outermost layer, so the code lists them in the opposite order. `route_layer` applies only to matched routes, so an unknown path returns 404 and not 401.

One layer, `render`, writes the body of every failure and logs it once. It also covers failures that no handler produced: a timeout, a panic, an oversized body, an unknown route.

### Server Limits

WARNING: `axum::serve` gives hyper no timer, so hyper's limit on receiving request headers never fires. A client can hold a connection for hours by sending one byte at a time.

Use [`server.rs`](../reference/exampleservice/crates/service/src/http/server.rs) on any port that clients reach. `axum::serve` is acceptable for a port that only the platform reaches, such as probes.

WARNING: hyper has one timer for a slow request head and for an idle connection. A short limit then closes connections that the proxy is about to reuse, and the client gets a 502. [`head_timer.rs`](../reference/exampleservice/crates/service/src/http/head_timer.rs) separates the two. Keep the idle timeout above the one of the proxy. [Deadlines](../../platform/operations.md#deadlines) has the values.

| Limit | Setting | Protects against |
|---|---|---|
| request head | `HTTP_HEADER_TIMEOUT` | slow clients that hold connections |
| idle connection | `HTTP_IDLE_TIMEOUT` | connections that nobody uses |
| request | `HTTP_REQUEST_TIMEOUT` | slow handlers and slow bodies |
| body | `HTTP_MAX_BODY_BYTES` | memory use |
| connections | `HTTP_MAX_CONNECTIONS` | file descriptor exhaustion |
| requests in progress | `HTTP_MAX_CONCURRENT_REQUESTS` | a queue that makes every request slow |

- Serve HTTP/1.1 only. An HTTP/2 client that answers pings keeps an idle connection for ever, so a few clients can use up the connection limit. The proxy speaks HTTP/2 to clients.
- Hyper has no timeout for writes. A client that stops reading keeps its connection. Put a proxy in front of a service that the internet reaches.
- Give a streaming or upload route its own limits with a separate router.

### Bodies And Queries

- Report all invalid fields together. A missing field is `Option::None`, and unknown properties go into a flattened map. `deny_unknown_fields` would stop at the first one.
- `serde` still stops at the first value of a wrong type. `serde_path_to_error` gives its path. Do not send the text of the error, because it quotes the value.
- Read query values as text, so that a wrong type gets the same answer as other fields.
- Fetch one row more than the page size to learn whether another page exists.
- Decode a cursor into a type. Reject values that the database cannot represent, or an edited cursor becomes a 500.

### OpenAPI

`utoipa` derives the document from the wire types. `make openapi` writes `api/openapi.json`. A test fails when the file is not current, and another compares real answers with its schemas. `make openapi-breaking` compares it with the main branch.

### Safe Retries

A `POST` that creates something follows [add-idempotent-write.md](../recipes/add-idempotent-write.md).

### Transport Security

The platform edge or a mesh terminates TLS. If the service itself faces the network, use `rustls` in the process, and fail at startup when a certificate cannot be loaded. [`examplegrpc`](../reference/examplegrpc/) shows that.

### CORS

Add no CORS layer unless a browser on another origin calls the API. Then use `tower_http::cors::CorsLayer` with a list of origins from the configuration. Never combine a wildcard or a reflected origin with credentials.

## Common Mistakes And Forbidden Patterns

- SQL or a business rule in a handler.
- A raw path or method token as a metric attribute. Clients can invent both.
- Logging request bodies or the `Authorization` header.
- `spawn` in a handler for work that must finish. Use the outbox.
- `CorsLayer::permissive()` in production.

## Verification And Proof

- [`widgets.rs`](../reference/exampleservice/crates/service/tests/it/widgets.rs) covers success, each failure with its code, and opaque answers for a timeout, a panic, and a storage failure.
- [`contract.rs`](../reference/exampleservice/crates/service/tests/it/contract.rs) compares answers with the platform fixtures and the published document.
- [`server.rs`](../reference/exampleservice/crates/service/tests/it/server.rs) proves the connection limits and the reuse of an idle connection over sockets.
- A test proves that one tenant cannot read another tenant's data.

Add a route with [add-http-endpoint.md](../recipes/add-http-endpoint.md). Pages for browsers are in [web-apps.md](web-apps.md), overload is in [resilience.md](../operations/resilience.md).
