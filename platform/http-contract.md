# HTTP Contract

The shape of every JSON API in the suite.

## Default Approach

### JSON

- Property names use `camelCase`.
- Timestamps are RFC 3339 strings in UTC with a `Z` suffix.
- Identifiers are strings. The server creates them as UUIDv7.
- Enum values are lowercase strings. Use `snake_case` for more than one word.
- Money is an object: `{"amountMinor": 1999, "currency": "USD"}`. `amountMinor` is an integer in the minor unit of the ISO 4217 currency. Never send money as a JSON decimal.
- Send an integer above 9007199254740991 (2^53 - 1) as a string.
- Emit every documented property. Use `null` for "known to be empty". Use `[]`, not `null`, for an empty list.

### Unknown Properties

- A server rejects unknown properties in a request body that it owns. The status is 400.
- A client ignores unknown properties in a response. This is what makes an added property a safe change.

### Errors

Every failure that the application produces uses [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) with `Content-Type: application/problem+json`. This includes unmatched routes, wrong methods, malformed JSON and unhandled errors. The HTTP parser answers malformed HTTP itself.

| Member | Rule |
|---|---|
| `type` | `/problems/<kebab-case-code>`. RFC 9457 recommends an absolute URI. Use one when the suite publishes its problem pages at a stable host. |
| `title` | short, fixed text for this type |
| `status` | same as the HTTP status |
| `detail` | safe text for this occurrence. Never include an internal type name, SQL or a stack trace. |
| `code` | stable `snake_case` value from the table below, or a domain code of the service. Clients branch on this member. |
| `requestId` | same value as the `X-Request-Id` response header |
| `errors` | validation failures only: `[{"field": "items.0.quantity", "code": "out_of_range", "message": "..."}]`. `field` is the JSON path as the client sent it. `code` is `required`, `invalid_type`, `invalid_format`, `out_of_range`, `too_short`, `too_long`, `not_allowed` or `unknown_field`. Translate the names of the validation library to these. |

| Condition | Status | `code` |
|---|---|---|
| malformed JSON | 400 | `malformed_request` |
| wrong type, unknown property, missing property, value out of range | 400 | `validation_failed` |
| idempotency key missing or invalid | 400 | `idempotency_key_invalid` |
| no token or invalid token | 401 | `unauthenticated` |
| valid token without permission | 403 | `forbidden` |
| resource or route absent, or resource owned by another tenant | 404 | `not_found` |
| method not supported on the route | 405 with `Allow` | `method_not_allowed` |
| conflict with current state | 409 | `conflict` or a domain code |
| stale `expectedVersion` | 409 | `version_conflict` |
| idempotency key still in progress | 409 with `Retry-After` | `idempotency_in_progress` |
| body over the limit | 413 | `payload_too_large` |
| content type not supported | 415 | `unsupported_media_type` |
| valid shape that breaks a domain rule | 422 | a domain code |
| idempotency key reused with a different body | 422 | `idempotency_key_reused` |
| rate limit | 429 with `Retry-After` | `rate_limited` |
| unhandled error | 500 | `internal_error` |
| required dependency unavailable | 503 | `dependency_unavailable` |
| too many requests in progress in this instance | 503 with `Retry-After` | `overloaded` |
| request deadline exceeded | 504 | `deadline_exceeded` |

If the client disconnects, no response can reach it. Write status 499 and `client_closed_request` to the access log.

### Lists

- Response: `{"items": [...], "nextCursor": "..."}`. `nextCursor` is a string, or `null` on the last page.
- Query: `pageSize` and `cursor`. The default page size is 20. The maximum is 100. Clamp a larger value. A value below 1 or not a number returns 400.
- A cursor is opaque and stable under inserts. Do not use offsets: they skip or repeat rows when data changes, and each page costs more than the last.
- Sort by a unique key. Add the identifier as the last sort column, or rows with equal values are lost between pages.
- Do not return a total count. Counting a large table is slow.

### Versions And Compatibility

- Do not put a version in a new URL.
- Adding a property, endpoint or optional parameter is compatible.
- A new enum value in a response breaks each client that rejects unknown values. A client maps an unknown value to a safe default. Add the value only when all clients do that.
- For a breaking change, add the resource under `/v2/`, keep the old one, and remove it only after its use reaches zero.
- Publish an OpenAPI 3.1 document for every HTTP API. CI fails on an unreviewed breaking change.

### Idempotent Writes

A `POST` that creates something or starts work requires `Idempotency-Key`. The semantics follow [draft-ietf-httpapi-idempotency-key-header](https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/), which is an Internet-Draft, not an RFC.

- The key matches `^[A-Za-z0-9._:-]{1,128}$`. The draft defines a quoted string. This suite sends the value without quotes.
- Scope the record to tenant, `sub`, operation and key. Another user must not receive the stored response.
- Compare a hash of the values in the path and the query together with the body. With the body alone, the same key on `/orders/2/copies` returns the stored answer of `/orders/1/copies`.
- Apply the body limit before you read the body to hash it.
- Use **one database transaction** for the claim, the change and the stored response. If it rolls back, the claim disappears and a retry can succeed.
- At the start of the transaction, take `pg_try_advisory_xact_lock` on a hash of the scope. If it returns false, return 409. Without the lock, a duplicate `INSERT` waits for the first transaction and never reports "in progress".
- Return the stored status and body on a replay. Add `Idempotency-Replayed: true`.
- Store only a 2xx response. After any other result or a cancelled request, the client can retry with the same key.
- Keep records for 24 hours. The same key runs again after that, so a client must not retry later.

### Concurrent Updates

Responses for mutable resources carry an integer `version`. An update sends `expectedVersion`. A mismatch returns 409.

### Headers And Limits

- `X-Request-Id`: accept `^[A-Za-z0-9._-]{1,64}$`. Replace anything else with a new value. Always return it.
- `traceparent`: accept and propagate [W3C Trace Context](https://www.w3.org/TR/trace-context/).
- Every response sets `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`. Authenticated responses set `Cache-Control: no-store`.
- The default body limit is 1 MiB. It applies when the body is read, in all middleware and handlers. An oversized request without a valid token therefore gets 401.
- The default server-side request deadline is 10 seconds.

### Middleware Order

From outside to inside: request ID, security headers, access log and metrics, panic or exception recovery, concurrency limit, body limit, deadline, authentication, rate limit, authorization, idempotency, handler. An error response at any layer therefore has a request ID, the security headers, a log record and a metric. Write the security headers when the response starts, because some frameworks clear headers when they handle an exception.

## Common Mistakes And Forbidden Patterns

- A second error format for framework errors, 404 or 405.
- A strict response parser in a client.
- An in-memory idempotency store in a service with more than one replica.
- An idempotency record that is not in the same transaction as the write.
- A `400` body that exposes a class or package name.

## Verification And Proof

- Compare a real error, validation error and list response with [the fixtures](fixtures/README.md).
- Test an unmatched route, a wrong method, malformed JSON and an unhandled error. Confirm the request ID and security headers on each.
- Send a body over the limit to the route that has idempotency. Confirm 413 and bounded memory.
- Send two requests with the same key at the same time. Confirm one effect and one 409.
- Cancel a request in progress, then retry with the same key. Confirm that the retry succeeds.
