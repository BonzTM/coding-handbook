# Recipe: Add External Client

Use this when the service calls another system over HTTP. The [security contract](../../platform/security.md#outbound-requests) and the [deadlines](../../platform/operations.md#deadlines) apply.

## Files To Touch

- `crates/core/src/` for a trait, if `core` needs the data
- `crates/service/src/clients/<name>.rs`
- `crates/service/src/config/` for the base URL and credentials
- `crates/service/tests/it/<name>.rs`
- `deny.toml`, if the crate is new

## Steps

1. Write down the limits of the other system: latency, rate, error codes, and which calls are safe to repeat.
2. Create one `reqwest::Client` at startup, with every limit set:

   ```rust
   let http = Client::builder()
       .connect_timeout(Duration::from_secs(1))
       .timeout(ATTEMPT_LIMIT)
       .redirect(Policy::none())
       .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
       .build()?;
   ```

3. Define an error type with the outcomes a caller can act on.
4. Define the answer. Ignore unknown members, and give an unknown value a safe meaning:

   ```rust
   #[derive(Debug, PartialEq, Eq, Deserialize)]
   #[serde(rename_all = "snake_case")]
   pub enum Availability {
       InStock,
       SoldOut,
       #[serde(other)]
       Unknown,
   }
   ```

5. Write one attempt. Build the path with `url.path_segments_mut()`. It encodes the value, so input cannot add a segment. Map each status on purpose:

   ```rust
   match answer.status() {
       StatusCode::OK => read(answer).await,
       StatusCode::NOT_FOUND => Err(QuoteError::NotFound),
       StatusCode::TOO_MANY_REQUESTS
       | StatusCode::BAD_GATEWAY
       | StatusCode::SERVICE_UNAVAILABLE
       | StatusCode::GATEWAY_TIMEOUT => Err(QuoteError::Unavailable {
           retry_after: retry_after(&answer),
       }),
       status => Err(QuoteError::Rejected(status)),
   }
   ```

6. Limit the size of the answer, and drop the text of the parser. It quotes the answer:

   ```rust
   /// Reads a JSON answer of limited size.
   async fn read<T: DeserializeOwned>(mut answer: Response) -> Result<T, QuoteError> {
       let mut body = Vec::new();
       let cut_off = |_: reqwest::Error| QuoteError::Unavailable { retry_after: None };
       while let Some(chunk) = answer.chunk().await.map_err(cut_off)? {
           if body.len() + chunk.len() > MAX_ANSWER_BYTES {
               return Err(QuoteError::Malformed);
           }
           body.extend_from_slice(&chunk);
       }
       // The text of this error quotes the answer.
       serde_json::from_slice(&body)
           .ok()
           .ok_or(QuoteError::Malformed)
   }
   ```

7. Repeat only what can succeed later:

   ```rust
   async fn retry(&self, item: &str, deadline: Instant) -> Result<Quote, QuoteError> {
       let mut attempt = 1;
       loop {
           let outcome = self.attempt(item).await;
           let Err(QuoteError::Unavailable { retry_after }) = &outcome else {
               return outcome;
           };
           let ceiling = Duration::from_millis(100 << attempt);
           let wait = retry_after.unwrap_or_else(|| ceiling.mul_f64(rand::random()));
           // A wait that does not fit only delays the answer to the caller.
           let left = deadline.saturating_duration_since(Instant::now());
           if attempt == MAX_ATTEMPTS || wait >= left {
               return outcome;
           }
           sleep(wait).await;
           attempt += 1;
       }
   }
   ```

8. Put one deadline around the loop with `tokio::time::timeout_at`.
9. Authenticate as this service. Get a token with the client credentials grant and the audience of the other service. Keep one for each tenant, as [security.md](../../platform/security.md#service-to-service) requires. Let one task renew it before it ends, as [`auth/keys.rs`](../reference/exampleservice/crates/service/src/auth/keys.rs) does with the signing keys. A request must not wait for the provider while the token is valid.
10. Drop the text of a `reqwest` error, or call `without_url()`. The URL can hold an identifier or a token.
11. Send the trace context. Record calls, retries, and duration, with the name of the dependency and the outcome as attributes.

For a write, send an `Idempotency-Key`, and use the same key for every attempt.

## Fetch A URL From A User

Such a URL can point to the metadata service of the cloud or to an internal system. Use a client of its own. The resolver checks the addresses, and the client connects to the ones it got, so a second lookup cannot give another address.

```rust
/// Resolves a name and refuses every address that is not public. The client
/// connects to these addresses, so a second lookup cannot give another one.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = lookup_host((name.as_str(), 0)).await?.collect();
            if found.iter().all(|address| is_public(address.ip())) {
                Ok(Box::new(found.into_iter()) as Addrs)
            } else {
                Err("the name has an address that is not public".into())
            }
        })
    }
}

fn is_public(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            let shared = first == 100 && (64..128).contains(&second);
            !(first == 0
                || shared
                || ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_broadcast())
        }
        IpAddr::V6(ip) => {
            let [first, second, ..] = ip.segments();
            // Only 2000::/3 is public. 6to4 and Teredo hold an IPv4 address.
            first & 0xe000 == 0x2000 && first != 0x2002 && (first, second) != (0x2001, 0)
        }
    }
}

/// Builds the client for URLs that a user supplies.
pub fn client() -> reqwest::Result<Client> {
    Client::builder()
        .dns_resolver(PublicOnly)
        // A proxy would resolve the name itself.
        .no_proxy()
        .redirect(Policy::none())
        .https_only(true)
        .connect_timeout(Duration::from_secs(1))
        .timeout(Duration::from_secs(3))
        .build()
}

/// Checks what the resolver does not see: the port, and an address in the URL.
pub fn check(url: &Url) -> anyhow::Result<()> {
    ensure!(url.scheme() == "https", "only https is allowed");
    ensure!(url.port().is_none(), "only the default port is allowed");
    let host = url.host_str().unwrap_or_default();
    let literal = host.trim_matches(['[', ']']).parse::<IpAddr>();
    ensure!(literal.map_or(true, is_public), "the address is not public");
    Ok(())
}
```

Call `check(&url)` before each request, and read the answer with a size limit.

## Invariants

- Every call ends within the caller's deadline.
- Only calls that are safe to repeat are retried.
- Certificate checks stay on.
- `core` depends on a trait and never on `reqwest`.

## Proof

- Start a local `axum` server on port 0 in the test. Return 502, 503, then 200, and count three calls. A 400 and a 404 give one call.
- A server that never answers leads to an error within the deadline.
- An input with `/` arrives as one encoded segment.
- A marked value in a broken answer does not appear in the error.
- `is_public` refuses each address class in IPv4 and IPv6, also `::ffff:10.0.0.1`. A name that resolves to a loopback address opens no connection.
- `make verify`
