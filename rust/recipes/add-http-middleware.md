# Recipe: Add HTTP Middleware

Use this when behavior applies to many routes and does not belong to one resource.

## Files To Touch

- `crates/service/src/http/<name>.rs`
- `crates/service/src/http/mod.rs` for the layer
- `crates/service/tests/it/`

## Steps

1. Look for an existing layer in `tower-http` first. It covers compression, CORS, CSRF, headers, limits, and timeouts.
2. Otherwise write an async function and wrap it with `from_fn` or `from_fn_with_state`:

   ```rust
   pub(crate) async fn read_only(
       State(closed): State<Arc<AtomicBool>>,
       request: Request,
       next: Next,
   ) -> Result<Response, ApiError> {
       if closed.load(Ordering::Relaxed) && !request.method().is_safe() {
           return Err(ApiError::from_status(StatusCode::SERVICE_UNAVAILABLE));
       }
       Ok(next.run(request).await)
   }
   ```

3. Decide where it belongs in the [layer order](../services/http-services.md#layer-order). The last `.layer(...)` call runs first.
4. Use `.route_layer(...)` when it must run only for routes that exist.
5. To pass a value inward, insert a typed value into the request extensions. To pass one outward, use the response extensions.
6. If it must act after the response, put that code in the `Drop` of a guard. Code after `next.run(...)` does not run when the client disconnects.

## Invariants

- Failures return `ApiError`, so the body and log stay uniform.
- The layer does not read the whole body unless a limit applies first.
- It takes its dependencies as state, not from a global.
- Probes stay outside it.

## Proof

- A test shows the behavior on one route and shows that other routes are unaffected when that is the intent.
- A test drops the request early if the layer records anything.
- `make verify`
