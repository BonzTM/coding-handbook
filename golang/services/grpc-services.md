# gRPC Services

How to build a gRPC service. Prefer HTTP between services unless you need streaming or a strict schema. See the [suite contract](../../platform/suite.md#calls-between-services).

## Default Approach

Copy [examplegrpc](../reference/examplegrpc/README.md).

### Contract

- Put each contract in `api/<domain>/v1/`. The version is part of the package name. It is not the release version.
- Give every method its own request and response message.
- When you remove a field, reserve its number and its name.
- The server creates identifiers and takes the tenant from the token. Neither is a request field.
- `buf lint` and `buf generate` run in the gate. `make api-breaking` compares with the main branch.
- Commit the stubs.

### Cross-Cutting Steps

gRPC has separate interceptors for unary calls and streams. [layers.go](../reference/examplegrpc/internal/api/grpc/layers.go) defines each step once and registers it for both. A unary interceptor alone leaves every stream without authentication.

The order from outside to inside is: metrics and trace, request ID, access log, recovery, limit of the calls in progress, deadline, authentication, handler. The health service skips the access log, the limit, the deadline and authentication, so the platform can probe a busy server.

### Errors

- One function maps a domain error to a code. A handler never creates a status.
- An invalid field returns `INVALID_ARGUMENT` with a `google.rpc.BadRequest` detail. Its `reason` is the shared [field code](../../platform/http-contract.md#errors).
- A conflict carries a `google.rpc.ErrorInfo` with a stable reason, so a client does not parse text.
- The message of an internal error is fixed text.

### Deadlines And Connections

- The server applies its own deadline to each call. A client can forget to send one. The shorter one applies, and the call ends with `DEADLINE_EXCEEDED`.
- A stream that waits in `Recv` or `Send` does not notice a context of the server. `interruptible` in [layers.go](../reference/examplegrpc/internal/api/grpc/layers.go) ends it.
- `GRPC_MAX_CONCURRENT_CALLS` limits the calls in progress. The server refuses the rest at once with `RESOURCE_EXHAUSTED` and a `google.rpc.RetryInfo` detail. A message over the size limit has the same code without the detail, and no retry helps.
- `GRPC_MAX_CONNECTIONS` limits the connections. The next one waits until another one closes.
- `MaxConcurrentStreams` is higher than the call limit. With a lower number, a client with one connection waits in silence and never gets the refusal.
- A stream that stays open needs its own limit and a heartbeat. Exempt it by name.
- Set `MaxConnectionAge`. A load balancer on the connection level never moves a long connection to a new instance.
- A client keeps one connection, sets a deadline for each call, and retries only `UNAVAILABLE`, and `RESOURCE_EXHAUSTED` with `RetryInfo`, on an idempotent method.

### TLS

- Outside development, the process terminates TLS or the configuration states that the platform does it. There is no silent plaintext.
- Use mutual TLS between services when no mesh provides it. It identifies the workload. It does not replace the [token](../../platform/security.md#service-to-service).

### Reflection And Health

- Server reflection is on only in development and test.
- `grpc.health.v1` gives the answer of `/readyz`. See [health.go](../reference/examplegrpc/internal/api/grpc/health.go). The server of the library says `SERVING` from its creation, so clients would send calls before the signing keys are loaded.
- `Watch` has no call deadline. It ends before the graceful stop, or one open watch holds the shutdown for the whole grace period.
- The kubelet probes `/livez` and `/readyz` on the HTTP port, because it cannot probe gRPC over TLS.

## Common Mistakes And Forbidden Patterns

- An interceptor for unary calls only.
- `GracefulStop` without a time limit. One open stream then blocks the shutdown.
- A generated type in `internal/core`.
- A raw error as the status message.

## Verification And Proof

- Tests call the server over an in-memory connection with all interceptors.
- One test opens a stream without a token and gets `UNAUTHENTICATED`.
- One table covers each code, the detail and the access record.
- A failed call appears in `rpc.server.call.duration` with its `rpc.status_code`. An update of `otelgrpc` can rename an attribute, and an alert on the old name then never fires.
- The process test reads `Watch` and `/readyz` before the keys, with the keys and in the drain. Both always agree.
- With a limit of one, a second call gets `RESOURCE_EXHAUSTED`, and the health service still answers.
- A stream that sends nothing ends at the limit of the server, although its client allows more.
- With a client CA, a client without a certificate cannot connect.
