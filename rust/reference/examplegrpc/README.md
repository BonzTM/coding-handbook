# examplegrpc

A complete gRPC service with mutual TLS and access tokens. It serves widgets from memory, so the transport stays in focus.

## Run It

```bash
make run                 # plaintext, no authentication, reflection on
```

```bash
grpcurl -plaintext localhost:9090 list
grpcurl -plaintext -d '{"id":"w1","name":"One"}' localhost:9090 widget.v1.WidgetService/CreateWidget
grpcurl -plaintext -d '{"page_size":10}' localhost:9090 widget.v1.WidgetService/ListWidgets
curl -i localhost:8080/readyz
```

Without settings, the service refuses to run. It needs a certificate, a key, a client authority, and a token issuer.

## Verify

```bash
make verify
```

No `protoc` is needed. The build script compiles the contract in Rust.

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `api/widget/v1/widget.proto` | the contract | [contracts-and-compatibility.md](../../foundations/contracts-and-compatibility.md) |
| `crates/api` | code generation and generated types, with relaxed lints | [grpc-services.md](../../services/grpc-services.md) |
| `crates/core` | widget rules, authorization, paging, the in-memory store | [crate-and-module-design.md](../../foundations/crate-and-module-design.md) |
| `grpc/mod.rs`, `grpc/admission.rs` | server limits, TLS, health, reflection, layer order | [grpc-services.md](../../services/grpc-services.md) |
| `grpc/widgets.rs`, `grpc/error.rs` | methods and the status mapping | [add-grpc-method.md](../../recipes/add-grpc-method.md) |
| `grpc/authenticate.rs`, `auth/` | access token checks for every method that is not public | [security.md](../../operations/security.md) |
| `grpc/audit.rs`, `grpc/contract.rs` | audit records, derived from the contract | [security.md](../../operations/security.md#audit-logging) |
| `grpc/protect.rs` | calls in progress, deadline of each call | [resilience.md](../../operations/resilience.md#limiting-work) |
| `grpc/observe.rs` | access log, trace, latency | [observability.md](../../operations/observability.md) |
| `probes.rs` | `/livez` and `/readyz` on a second port | [observability.md](../../operations/observability.md#probes) |

## Design Notes

- **Field failures carry a `google.rpc.BadRequest` detail.** Clients map each one to an input.
- **A call that is cut off is still recorded.** A disconnect drops it from outside our layers, so the record is written in `Drop`.
- **Our own layer ends a slow call** with `DEADLINE_EXCEEDED`. `tonic` alone would report `CANCELLED`.
- **The health service follows `/readyz`.** Clients that balance the load ask only the health service.
- **Metric attributes come from the contract.** Any other method name is counted as `unknown`.
- **A new method is audited** unless the contract marks it with `NO_SIDE_EFFECTS`.
- **Health watches end when the server drains.** An open stream would hold up the shutdown.
- **Connections are closed after 30 minutes.** Clients then reconnect and spread over new replicas.

## What It Leaves Out

- Storage. Use the `db/` module of `exampleservice`.
- Safe retries of `CreateWidget`. The client chooses the id here, so a repeat gives `ALREADY_EXISTS`. A method that creates its own id needs an [idempotency key](../../recipes/add-idempotent-write.md) in the metadata.
- A new certificate without a restart.
- Streaming methods. The rules are in [grpc-services.md](../../services/grpc-services.md#streaming).
