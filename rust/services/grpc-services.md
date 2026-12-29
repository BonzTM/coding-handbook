# gRPC Services

gRPC defaults for services that need a typed contract, streaming, or clients in several languages. The working example is [../reference/examplegrpc/](../reference/examplegrpc/).

## Default Approach

The [platform](../../platform/operations.md#metrics) owns the metric name. The [security contract](../../platform/security.md) owns tokens and audit.

- Use `tonic` with `prost`.
- Write the contract first, under `api/<package>/v1/`.
- Generate code in a build script. Do not commit the output.

### Layout

```text
api/widget/v1/widget.proto
crates/
  api/       # build.rs and generated types, with its own lints
  core/      # domain rules
  service/   # grpc/, probes, configuration
```

Generated code has its own crate so that its lint exceptions do not spread. Other Rust services can depend on that crate for the client.

### Code Generation

[`build.rs`](../reference/examplegrpc/crates/api/build.rs) compiles the contract with `protox`, a Protobuf compiler written in Rust. Contributors and container builds then need no `protoc`. The output goes to `OUT_DIR`, so it always matches the `.proto` file. This is why Rust does not commit generated code, as other languages do.

If your organization already runs `buf`, add `buf lint` and `buf breaking` to CI. They check style and compatibility. They do not replace the build script.

### Contract Rules

- Version the package from the start: `package widget.v1;`.
- Give each method its own request and response message, even when one is empty.
- Never reuse or renumber a field. Reserve the numbers and names of removed fields.
- Start each enum with an `_UNSPECIFIED = 0` value and reject it on input.
- Use `google.protobuf.Timestamp` for instants.
- Mark each method that changes nothing with `option idempotency_level = NO_SIDE_EFFECTS;`. The server audits every other method.
- `proto3` cannot tell an unset number from zero. Use `optional` when the difference matters, or give zero a documented meaning.

### Server Methods

A method reads the caller from the request extensions, parses the message into a `core` command, calls one use case, and maps the result. [`widgets.rs`](../reference/examplegrpc/crates/service/src/grpc/widgets.rs) shows three.

Return `Unauthenticated` when the caller is missing. The method then fails closed if someone removes the authentication layer.

### Status Mapping

One module maps errors: [`error.rs`](../reference/examplegrpc/crates/service/src/grpc/error.rs).

| `core` outcome | Code |
|---|---|
| invalid fields | `INVALID_ARGUMENT`, with a `google.rpc.BadRequest` detail for each field |
| no valid caller | `UNAUTHENTICATED` |
| missing role | `PERMISSION_DENIED` |
| absent | `NOT_FOUND` |
| duplicate | `ALREADY_EXISTS` |
| storage does not answer | `UNAVAILABLE` |
| too many calls in progress | `RESOURCE_EXHAUSTED`, with a retry delay |
| time limit | `DEADLINE_EXCEEDED` |
| bug, or a statement that storage refuses | `INTERNAL` |

Build the detail with `tonic-types`. Clients can then map violations to form fields without parsing text.

### Deadlines

- [`protect.rs`](../reference/examplegrpc/crates/service/src/grpc/protect.rs) ends each call at the deadline of the client or at `GRPC_CALL_TIMEOUT`, whichever is shorter. It answers `DEADLINE_EXCEEDED`.
- `Server::timeout` stays as the outer limit, one second later. `tonic` reports it as `CANCELLED`, which looks like a client that went away.
- `tonic` also ends a call at the deadline of the client. The layer ends 20 ms earlier. On a busy machine `tonic` can still win, and such a call then counts as `CANCELLED`.
- A timeout drops the handler. See [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md#cancellation-is-dropping).
- The outer timeout and a client that disconnects drop your own layers too, so code after `next.run(...)` does not run. [`observe.rs`](../reference/examplegrpc/crates/service/src/grpc/observe.rs) records the call in `Drop` for that reason.
- `Server::timeout` covers the start of a stream, not each message. Put a limit on idle streams yourself.
- Every client call sets a deadline.

### Cross-Cutting Layers

Use a `tower` or `axum` layer. An `Interceptor` is synchronous, so it cannot wait for a signing key. [`authenticate.rs`](../reference/examplegrpc/crates/service/src/grpc/authenticate.rs) covers every path that is not on its list of public ones, so a new service needs a token by default. `Routes::into_axum_router()` lets you use `axum` middleware on gRPC routes.

Each method starts with `permitted`, which checks the role before the method looks at a field. `tonic` decodes the message before that, so only bytes that are not a valid message fail earlier.

### Transport Security

- Mutual TLS is the default in the reference. The server demands a client certificate signed by a configured authority.
- `TLS_MODE=plaintext` is for local work and for a mesh sidecar that already provides mutual TLS. The process logs a warning.
- A certificate that cannot be read stops startup. The server never falls back to plaintext.
- Set `ServerTlsConfig::timeout`. Without it, a client that connects and sends nothing holds its connection.
- A client certificate identifies a workload. It does not identify a user. Authorize users with a token.
- The server reads its certificate once. After a rotation, restart it. A mesh does this for you.

### Health, Reflection, And Metrics

- Register `tonic-health` for clients and load balancers. It gives the same answer as `/readyz`: not serving before the signing keys are loaded, and not serving from the start of the drain. The server still answers calls during the drain delay.
- After that delay, clear the health entries. That ends open `Watch` streams. One watcher would otherwise hold up the drain until the grace period ends.
- Do not log or count health checks.
- Point Kubernetes probes at the HTTP port. Its native gRPC probe cannot present a client certificate, so it fails with mutual TLS.
- Keep reflection off by default. It publishes the whole contract to anyone who can connect.
- Serve `/livez` and `/readyz` over HTTP on a separate port that only the platform reaches.

### Connections And Load Balancing

`tonic` has no limit on the number of connections. [`admission.rs`](../reference/examplegrpc/crates/service/src/grpc/admission.rs) takes a permit for each accepted connection and gives it back when the connection closes. Set `GRPC_MAX_CONNECTIONS` below the file descriptor limit. It also waits after a failed accept. `tonic` tries again at once, and uses a whole core when no file descriptor is left.

A limit on connections does not limit the work, because one connection carries many calls. `GRPC_MAX_CONCURRENT_CALLS` limits the calls in progress. Health checks do not count.

One HTTP/2 connection carries many calls, so a connection-level load balancer sends one client to one replica. Set `max_connection_age` so that clients reconnect and spread out. For even balance, use a balancer that understands HTTP/2.

### Streaming

- Use a stream for a sequence that is long or open-ended. Use pagination for a list.
- Send items through a bounded channel. A slow client then slows the producer.
- Stop producing when the send fails. The client has gone away.
- End open streams when the process drains.

## Common Mistakes And Forbidden Patterns

- A handler that returns generated types from `core`.
- `Status::internal(error.to_string())`. It sends internal detail to the client.
- A flat `INVALID_ARGUMENT` text for a form with five fields.
- A method name taken from the request path as a metric attribute. Accept only names from the descriptors of the contract, as [`contract.rs`](../reference/examplegrpc/crates/service/src/grpc/contract.rs) does. The status code is not enough, because authentication can answer before routing.
- Default message limits left unreviewed. `tonic` accepts 4 MiB.
- A channel created for each call. Create one and clone it.

## Verification And Proof

- Tests use the generated client over a loopback socket.
- A test decodes the `BadRequest` detail and checks its fields.
- A TLS test proves that a missing or foreign client certificate is refused.
- A test proves that a call that times out is still counted.
- A test opens a health watch, stops the server, and sees it end.
- A test connects without starting a TLS handshake and is disconnected.
- [`process.rs`](../reference/examplegrpc/crates/service/tests/it/process.rs) reads the access and audit records of the built binary.
- A smoke test works against a local server:

```bash
grpcurl -plaintext -d '{"id":"w1","name":"One"}' localhost:9090 widget.v1.WidgetService/CreateWidget
```

Steps: [add-grpc-method.md](../recipes/add-grpc-method.md).
