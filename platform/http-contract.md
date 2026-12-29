# HTTP Contract

The shape of every JSON API in the suite.

## Default Approach

### JSON

- Property names use `camelCase`.
- Timestamps are RFC 3339 strings in UTC with a `Z` suffix.
- Identifiers are strings. The server creates them as UUIDv7.
- Enum values are lowercase strings. Use `snake_case` for more than one word.
- Money is an object: `{"amountMinor": 1999, "currency": "USD"}`. `amountMinor` is an integer in the minor unit of the ISO 4217 currency. Never send money as a JSON decimal.
- Emit every documented property. Use `null` for "known to be empty". Use `[]`, not `null`, for an empty list.

### Unknown Properties

- A server rejects unknown properties in a request body that it owns. The status is 400.
- A client ignores unknown properties in a response. This is what makes an added property a safe change.

### Errors

Every failure uses [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) with `Content-Type: application/problem+json`. This includes unmatched routes, wrong methods, malformed JSON and unhandled errors.

| Member | Rule |
|---|---|
| `type` | `/problems/<kebab-case-code>`. RFC 9457 recommends an absolute URI. Use one when the suite publishes its problem pages at a stable host. |
| `title` | short, fixed text for this type |
| `status` | same as the HTTP status |
| `detail` | safe text for this occurrence. Never include an internal type name, SQL or a stack trace. |
| `code` | stable `snake_case` value. Clients branch on this member. |
| `requestId` | same value as the `X-Request-Id` response header |
| `errors` | validation failures only: `[{"field": "items.0.quantity", "code": "out_of_range", "message": "..."}]`. `field` is the JSON path as the client sent it. |

| Condition | Status |
|---|---|
| malformed JSON, wrong type, unknown property, missing property, value out of range | 400 |
| no token or invalid token | 401 |
| valid token without permission | 403 |
| resource absent, or owned by another tenant | 404 |
| conflict with current state, or idempotency key still in progress | 409 |
| body over the limit | 413 |
| valid shape that breaks a domain rule, or idempotency key reused with a different body | 422 |
| rate limit | 429 with `Retry-After` |
| unhandled error | 500 |
| required dependency unavailable | 503 |
| request deadline exceeded | 504 |

### Lists

- Response: `{"items": [...], "nextCursor": "..."}`. `nextCursor` is `null` on the last page.
- Query: `pageSize` and `cursor`. The default page size is 20. The maximum is 100. Clamp a larger value.
- A cursor is opaque and stable under inserts. Do not use offsets.

### Versions And Compatibility

- Do not put a version in a new URL.
- Adding a property, endpoint or optional parameter is compatible.
- For a breaking change, add the resource under `/v2/`, keep the old one, and remove it only after its use reaches zero.
- Publish an OpenAPI 3.1 document for every HTTP API. CI fails on an unreviewed breaking change.

### Idempotent Writes

A `POST` that creates something or starts work requires `Idempotency-Key`. The semantics follow [draft-ietf-httpapi-idempotency-key-header](https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/), which is an Internet-Draft, not an RFC.

- The key is 1 to 128 characters. A missing or longer key returns 400.
- Scope the key to tenant, operation and key.
- Apply the body limit before you read the body to hash it.
- Claim the key, write the change and store the response in **one database transaction**. If the transaction rolls back, the claim disappears and a retry can succeed.
- Return the stored status and body on a replay. Add `Idempotency-Replayed: true`.
- Never store a 5xx response or a cancelled request. The client must be able to retry.
- Keep records for 24 hours.

### Concurrent Updates

Responses for mutable resources carry an integer `version`. An update sends `expectedVersion`. A mismatch returns 409.

### Headers And Limits

- `X-Request-Id`: accept `^[A-Za-z0-9._-]{1,64}$`. Replace anything else with a new value. Always return it.
- `traceparent`: accept and propagate [W3C Trace Context](https://www.w3.org/TR/trace-context/).
- Every response sets `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`. Authenticated responses set `Cache-Control: no-store`.
- The default body limit is 1 MiB. It applies to all middleware and handlers that read the body.
- The default server-side request deadline is 10 seconds.

### Middleware Order

From outside to inside: request ID, access log and metrics, panic or exception recovery, security headers, body limit, deadline, authentication, rate limit, authorization, idempotency, handler. An error response at any layer therefore has a request ID, a log record and a metric.

## Common Mistakes And Forbidden Patterns

- A second error format for framework errors, 404 or 405.
- A strict response parser in a client.
- An in-memory idempotency store in a service with more than one replica.
- An idempotency record that is not in the same transaction as the write.
- A `400` body that exposes a class or package name.

## Verification And Proof

- Compare a real error, validation error and list response with [the fixtures](fixtures/README.md).
- Test an unmatched route, a wrong method, malformed JSON and an unhandled error.
- Send a body over the limit to the route that has idempotency. Confirm 413 and bounded memory.
- Cancel a request in progress, then retry with the same key. Confirm that the retry succeeds.
