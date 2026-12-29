# gRPC Services

gRPC defaults for services that need a typed contract, streaming, or clients in several languages. The working example is [../reference/examplegrpc/](../reference/examplegrpc/).

## Default Approach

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

[`build.rs`](../reference/examplegrpc/crates/api/build.rs) compiles the contract with `protox`, a Protobuf compiler written in Rust. Contributors and container builds then need no `protoc`. The output goes to `OUT_DIR`, so it always matches the `.proto` file.

If your organization already runs `buf`, add `buf lint` and `buf breaking` to CI. They check style and compatibility. They do not replace the build script.

### Contract Rules

- Version the package from the start: `package widget.v1;`.
- Give each method its own request and response message, even when one is empty.
- Never reuse or renumber a field. Reserve the numbers and names of removed fields.
- Start each enum with an `_UNSPECIFIED = 0` value and reject it on input.
- Use `google.protobuf.Timestamp` for instants.
- `proto3` cannot tell an unset number from zero. Use `optional` when the difference matters, or give zero a documented meaning.

### Server Methods

A method reads the caller from the request extensions, parses the message into a `core` command, calls one use case, and maps the result. [`widgets.rs`](../reference/examplegrpc/crates/service/src/grpc/widgets.rs) shows three.

Return `Unauthenticated` when the caller is missing. The method then fails closed if someone removes the interceptor.

### Status Mapping

One module maps errors: [`error.rs`](../reference/examplegrpc/crates/service/src/grpc/error.rs).

| `core` outcome | Code |
|---|---|
| invalid fields | `INVALID_ARGUMENT`, with a `google.rpc.BadRequest` detail for each field |
| no valid caller | `UNAUTHENTICATED` |
| missing role | `PERMISSION_DENIED` |
| absent | `NOT_FOUND` |
| duplicate | `ALREADY_EXISTS` |
| storage failure | `UNAVAILABLE` |
| bug | `INTERNAL` |

Build the detail with `tonic-types`. Clients can then map violations to form fields without parsing text.

### Deadlines

- `Server::timeout` limits every call. When the client also sends a deadline, the shorter one wins.
- `tonic` reports its own timeout as `CANCELLED`, not `DEADLINE_EXCEEDED`. Its documentation says so. Treat both as a timeout in clients and dashboards.
- A timeout drops the handler. See [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md#cancellation-is-dropping).
- The timeout wraps your own layers, so code after `next.run(...)` does not run. [`observe.rs`](../reference/examplegrpc/crates/service/src/grpc/observe.rs) records the call in `Drop` for that reason.
- `Server::timeout` covers the start of a stream, not each message. Put a limit on idle streams yourself.
- Every client call sets a deadline.

### Cross-Cutting Layers

An `Interceptor` is synchronous and sees only metadata. Use it for authentication that needs no I/O. Use a `tower` or `axum` layer for logs, metrics, panics, and anything asynchronous. `Routes::into_axum_router()` lets you use `axum` middleware on gRPC routes.

### Transport Security

- Mutual TLS is the default in the reference. The server demands a client certificate signed by a configured authority.
- `TLS_MODE=plaintext` is for local work and for a mesh sidecar that already provides mutual TLS. The process logs a warning.
- A certificate that cannot be read stops startup. The server never falls back to plaintext.
- Set `ServerTlsConfig::timeout`. Without it, a client that connects and sends nothing holds its connection.
- A client certificate identifies a workload. It does not identify a user. Authorize users with a token.

### Health, Reflection, And Metrics

- Register `tonic-health` for clients and load balancers. Set the service to not serving when draining starts.
- Then clear the health entries. That ends open `Watch` streams. One watcher would otherwise hold up the drain until the grace period ends.
- Point Kubernetes probes at the HTTP port. Its native gRPC probe cannot present a client certificate, so it fails with mutual TLS.
- Keep reflection off by default. It publishes the whole contract to anyone who can connect.
- Serve `/livez`, `/readyz`, and `/metrics` over HTTP on a separate port that only the platform reaches.

### Connections And Load Balancing

`tonic` has no limit on the number of connections. [`admission.rs`](../reference/examplegrpc/crates/service/src/grpc/admission.rs) takes a permit for each accepted connection and gives it back when the connection closes. Set `GRPC_MAX_CONNECTIONS` below the file descriptor limit.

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
- A method name taken from the request path as a metric label. Accept only names from the contract's descriptors, as [`observe.rs`](../reference/examplegrpc/crates/service/src/grpc/observe.rs) does. The status code is not enough, because authentication can answer before routing.
- Default message limits left unreviewed. `tonic` accepts 4 MiB.
- A channel created for each call. Create one and clone it.

## Verification And Proof

- Tests use the generated client over a loopback socket.
- A test decodes the `BadRequest` detail and checks its fields.
- A TLS test proves that a missing or foreign client certificate is refused.
- A test proves that a call that times out is still counted.
- A test opens a health watch, stops the server, and sees it end.
- A test connects without starting a TLS handshake and is disconnected.
- A smoke test works against a local server:

```bash
grpcurl -plaintext -d '{"id":"w1","name":"One"}' localhost:9090 widget.v1.WidgetService/CreateWidget
```

## Where To Go Next

- Adding a method: [../recipes/add-grpc-method.md](../recipes/add-grpc-method.md)
- Changing a contract: [../foundations/contracts-and-compatibility.md](../foundations/contracts-and-compatibility.md)
