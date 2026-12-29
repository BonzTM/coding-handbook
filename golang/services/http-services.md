# HTTP Services

How to build an HTTP service on `net/http`. The wire rules, such as JSON, errors, lists, headers and the middleware order, are in the [HTTP contract](../../platform/http-contract.md). This page says how Go implements them.

## Default Approach

- Use `http.ServeMux` with method patterns: `mux.HandleFunc("GET /widgets/{id}", ...)`.
- `internal/api/http` translates. `internal/core` decides.
- Copy [the reference package](../reference/exampleservice/internal/api/http/).

| File | Content |
|---|---|
| `server.go` | routes and the middleware chain |
| `middleware.go` | cross-cutting steps |
| `handlers.go` | one method for each route |
| `problem.go` | domain error to status and code |

### Handlers

A handler decodes the input, calls one use case, and encodes the result or the error. It holds no rule of the domain.

- Decode with `encoding/json/v2` and reject unknown members. See [serialization.md](../foundations/serialization.md).
- Map every error in one function. A handler never writes an error by itself. See [errors-and-logging.md](../foundations/errors-and-logging.md).
- A 404 and a 405 from the mux are problem documents too.

### Contract

Write `api/openapi.yaml` first and commit it. The HTTP tests validate each response against it, so the code and the contract cannot drift. `make api-breaking` compares it with the main branch. [ADR 0003](../decisions/0003-openapi-document-with-contract-tests.md) says why the server code is not generated.

### Lists

- Sort by the cursor column and then by the identifier, as [queries.sql](../reference/exampleservice/internal/db/queries.sql) does. Two rows with the same time otherwise make a page skip or repeat a row.
- Do not use offsets, also not for a small list. An insert moves every later page, so a client sees a row twice or misses one, and the database reads all skipped rows.
- Do not return a total count of a large table. The count reads every row for each page.

### Server Limits

| Setting | Purpose |
|---|---|
| `ReadHeaderTimeout`, `ReadTimeout` | end slow connections |
| `IdleTimeout` | [longer than the proxy in front](../../platform/operations.md#deadlines). A shorter one closes a connection that the proxy is about to use, and the client gets a 502. |
| `HTTP_MAX_CONCURRENT_REQUESTS` | refuse a request at once when too many are in progress |
| `http.MaxBytesReader` in a middleware | limit every read of the body, also in a middleware |
| request deadline on the context | cancel the work. `WriteTimeout` does not cancel a handler. |
| `statement_timeout` of the database | stop a query when the client does not |

A response wrapper must have an `Unwrap` method. Without it, `http.ResponseController` cannot flush or set a deadline.

### TLS

The platform edge terminates TLS. The process listens in plaintext inside the network of the platform. Do not add TLS in the process when the platform already encrypts the hop. It adds a second certificate that can expire. When a service must terminate TLS itself, use the pattern of the [gRPC reference](../reference/examplegrpc/internal/api/grpc/tls.go): a configured certificate that does not load stops the start.

### CORS And Rate Limits

- CORS is [off by default](../../platform/security.md#browsers). If you need it, answer the preflight before authentication and use an exact allowlist.
- The gateway applies coarse limits. Add a limit per caller after authentication when the specification asks for one. See [resilience.md](../operations/resilience.md#rate-limits).

## Common Mistakes And Forbidden Patterns

- A body limit in the JSON decoder only. A middleware that reads the body first has no limit.
- Authentication outside the access log. An outage of the identity provider then shows no traffic instead of errors.
- A handler that queries the database.
- An error text of a library or driver in a response.
- A list without a page limit.

## Verification And Proof

- Tests call the complete handler chain, not a handler alone.
- One table covers each failure: status, code, access record and problem shape.
- A body over the limit returns 413, and the process reads no more than the limit. Use a finite body in the test.
- A handler that waits forever returns 504 after the deadline.
