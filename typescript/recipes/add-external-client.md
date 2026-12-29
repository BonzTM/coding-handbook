# Recipe: Add External Client

Use this when a backend calls an HTTP service. Rules: [outbound requests](../operations/security.md#outbound-requests) and [resilience](../operations/resilience.md).

## Files To Touch

- `src/lib/http/<name>-client.ts` and its test; the port in `src/core/`
- the configuration schema and `.env.example`
- contract fixtures and runbook

## Steps

1. Define the port from the use case, not from the vendor SDK.
2. Take the origin from configuration. Allow `https`, and no credentials in the URL. Join only relative paths that the code owns.
3. Start from [fetch-json.ts](../reference/exampleservice/src/lib/http/fetch-json.ts). It joins the caller's signal with a time limit, checks the content type, bounds the bytes and refuses redirects. Pass the method, the token and the body in its options.
4. Take the attempt count and time limits from the [deadlines](../../platform/operations.md#deadlines). For another service, get a token with the client credentials grant.
5. Parse each success and each problem with `z.object`.
6. Wrap a call that is safe to repeat in [retry.ts](../reference/exampleservice/src/lib/http/retry.ts), in this layer only. It fails at once when `Retry-After` does not fit the deadline. Limit the parallel calls.
7. Count calls, duration and retries by dependency and result. Log a failure once.
8. Create the client in composition. Close it during the shutdown.

```bash
npm test -- src/lib/http/<name>-client.test.ts
npm run verify
```

## Invariants To Preserve

- Core knows no `fetch`, URL or vendor type.
- No credential, full URL, body or identifier appears in a log or a metric.

## Proof

- Tests against a local server cover the request, the credentials, a timeout, an abort, a redirect and the size limit.
- Tests cover malformed JSON, a wrong content type, an error status, a `Retry-After` that is too long, exhausted retries and a refused address: loopback, private, link-local, multicast and unspecified, in IPv4 and IPv6.
- `npm run verify` is green.
