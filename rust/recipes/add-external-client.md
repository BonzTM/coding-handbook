# Recipe: Add External Client

Use this when the service calls another system over HTTP.

## Files To Touch

- `crates/core/src/` for a trait, if `core` needs the data
- `crates/service/src/clients/<name>.rs`
- `crates/service/src/config.rs` for the base URL and credentials
- `crates/service/tests/it/<name>.rs`
- `deny.toml`, if the crate is new

## Steps

1. Write down the other system's limits: latency, rate, error codes, and which calls are safe to repeat.
2. Create one `reqwest::Client` at startup, with every limit set:

   ```rust
   let http = Client::builder()
       .connect_timeout(Duration::from_secs(1))
       .timeout(ATTEMPT_TIMEOUT)
       .redirect(Policy::none())
       .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
       .build()?;
   ```

3. Define an error type with the outcomes a caller can act on.
4. Write one attempt. Map each status on purpose:

   ```rust
   match response.status() {
       StatusCode::OK => response.json().await.map_err(unavailable),
       StatusCode::NOT_FOUND => Err(QuoteError::NotFound),
       StatusCode::TOO_MANY_REQUESTS => Err(QuoteError::Unavailable(None)),
       status if status.is_server_error() => Err(QuoteError::Unavailable(None)),
       status => Err(QuoteError::Rejected(status)),
   }
   ```

5. Wrap it in a retry loop that repeats only `Unavailable`:

   ```rust
   let mut attempt = 1;
   loop {
       match self.attempt(item).await {
           Err(QuoteError::Unavailable(_)) if attempt < MAX_ATTEMPTS => {
               sleep(self.backoff.delay(attempt, rand::random())).await;
               attempt += 1;
           }
           outcome => return outcome,
       }
   }
   ```

6. Put one deadline around the loop with `tokio::time::timeout_at`.
7. Build paths with `url.path_segments_mut()`. It encodes the value, so input cannot add a segment.
8. Remove the URL from errors with `error.without_url()` when it can hold an identifier or a token.
9. Send the trace context. Record latency and outcome under a fixed name for the dependency.

## Invariants

- Every call ends within the caller's deadline.
- Only calls that are safe to repeat are retried.
- Certificate checks stay on.
- The response size is limited when the other side is not trusted.
- `core` depends on a trait and never on `reqwest`.

## Proof

- Start a local `axum` server on port 0 in the test. Return 502 twice, then 200, and count three calls.
- A server that never answers leads to an error within the deadline.
- An input with `/` arrives as one encoded segment.
- `make verify`
