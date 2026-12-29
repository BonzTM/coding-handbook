# Errors And Logging

How an error travels from its cause to the client and to the log. Log field names are in the [operations contract](../../platform/operations.md#logs). Client error codes are in the [HTTP contract](../../platform/http-contract.md#errors).

## Default Approach

### Return Errors

- Add context where it helps: `fmt.Errorf("create widget: %w", err)`. Do not wrap at every return.
- `%w` makes the inner error part of your API. In a public library, use `%v` when callers must not depend on it.
- Compare with `errors.Is`. Get a typed error with `errors.AsType[*T](err)`. Never compare text.
- An adapter translates the errors of its library into errors of `internal/core`. No other package sees a driver error.

| Kind | Use |
|---|---|
| sentinel, such as `core.ErrNotFound` | the caller decides on one condition |
| type, such as `*core.ValidationError` | the caller needs data |
| wrapped error without a kind | the caller only needs to know that it failed |

### Map Errors Once

The transport has one function that turns an error into a status and a code: [problem.go](../reference/exampleservice/internal/api/http/problem.go) for HTTP and [errors.go](../reference/examplegrpc/internal/api/grpc/errors.go) for gRPC.

- An unknown error is a 500 with fixed text. The detail goes to the log.
- A deadline of the server is a 504. A client that left is not an error of the server.
- An unavailable dependency is a 503.

### Log Errors Once

- Log an error where it is handled: the transport for a request, the consumer for a message, `run` for the process.
- A function that returns an error does not log it.
- Use `telemetry.ErrorAttrs(err)`. It gives the innermost type, so an operator can group records by cause.
- Use the levels in this way: `error` for a failure that needs a person, `warn` for a failure that the process handled, `info` for an event of the lifecycle or an access record.

### Panic

- Panic only for a defect of the program, such as an impossible branch or an invalid constant pattern.
- Recover at the boundary of a unit of work, log the stack, and fail that unit only.
- In HTTP, panic again with `http.ErrAbortHandler` after the headers went out. The client then sees a broken response and not a complete one.

## Common Mistakes And Forbidden Patterns

- An error in the log of three layers.
- A secret, a token, a query string or a body in a log or in an error.
- `_ = f()` without a reason.
- `fmt.Print` or the `log` package.
- A message with values in the text. Search and grouping then fail.

## Verification And Proof

- A table test covers each domain error: status, code and exactly one log record.
- A test with an internal error searches the response for its text and does not find it.
