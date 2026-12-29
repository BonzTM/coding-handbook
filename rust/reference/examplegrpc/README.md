# examplegrpc

A complete gRPC service with mutual TLS. It serves the same widgets as `exampleservice`, from memory, so the transport stays in focus.

## Run It

```bash
make run                 # plaintext, no authentication, reflection on
```

```bash
grpcurl -plaintext localhost:9090 list
grpcurl -plaintext -d '{"id":"w1","name":"One"}' localhost:9090 widget.v1.WidgetService/CreateWidget
grpcurl -plaintext -d '{"page_size":10}' localhost:9090 widget.v1.WidgetService/ListWidgets
curl localhost:8080/metrics
```

Started with no settings, the service refuses to run. It needs a certificate, a key, a client authority, and a token.

## Verify

```bash
make verify
```

No `protoc` is needed. The build script compiles the contract in Rust.

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `api/widget/v1/widget.proto` | the contract | [foundations/contracts-and-compatibility.md](../../foundations/contracts-and-compatibility.md) |
| `crates/api` | code generation and generated types, with relaxed lints | [services/grpc-services.md](../../services/grpc-services.md) |
| `crates/core` | widget rules, authorization, paging, the in-memory store | [foundations/crate-and-module-design.md](../../foundations/crate-and-module-design.md) |
| `crates/service/src/grpc/mod.rs` | server limits, TLS, health, reflection, layer order | [services/grpc-services.md](../../services/grpc-services.md) |
| `grpc/widgets.rs`, `grpc/error.rs` | methods and the status mapping | [recipes/add-grpc-method.md](../../recipes/add-grpc-method.md) |
| `grpc/authenticate.rs` | constant-time check of a shared token | [operations/security.md](../../operations/security.md) |
| `grpc/observe.rs` | access log, trace, latency | [operations/observability.md](../../operations/observability.md) |
| `probes.rs` | `/livez`, `/readyz`, `/metrics` on a second port | [operations/observability.md](../../operations/observability.md) |

## Design Notes

- **Field failures carry a `google.rpc.BadRequest` detail.** Clients map each one to an input.
- **A call that times out is still recorded.** `tonic` drops it from outside our layers, so the record is written in `Drop`. The client sees `CANCELLED`.
- **Metric labels come from the contract.** Any other method name is counted as `unknown`.
- **Health watches end when the server drains.** An open stream would hold up the shutdown.
- **One shared token identifies one internal client.** It has at least 32 characters. To identify users, verify tokens as `exampleservice` does.
- **The number of connections is limited.** `tonic` has no setting for that, so `grpc/admission.rs` holds a permit for each connection.
- **Connections are closed after 30 minutes.** Clients then reconnect and spread over new replicas.

## What It Leaves Out

- Storage. Use the `db/` module of `exampleservice`.
- Streaming methods. The rules are in [services/grpc-services.md](../../services/grpc-services.md#streaming).
- Audit records. Copy the approach of `audit.rs` in `exampleservice`.
