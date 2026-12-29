# examplegrpc

The gRPC reference of the Go handbook. It has the same widget domain as [exampleservice](../exampleservice/README.md).

It keeps its data in memory, so its config refuses every environment except `development` and `test`. For production, add `internal/db` and the `-migrate` mode of exampleservice and remove that rule from `internal/config`.

## Run

```bash
cp .env.example .env
make run
```

gRPC listens on 9090. `/livez` and `/readyz` listen on HTTP port 8080, because a kubelet cannot probe a gRPC port that uses TLS.

```bash
grpcurl -plaintext localhost:9090 list
grpcurl -plaintext -d '{"name":"One"}' localhost:9090 widget.v1.WidgetService/CreateWidget
grpcurl -plaintext -d '{"page_size":2}' localhost:9090 widget.v1.WidgetService/ListWidgets
```

`list` needs server reflection, which is on only in development and test.

## Verify

```bash
make verify
make api-breaking BASE=origin/main
```

`make gen` rebuilds the stubs. `make verify` fails when they are stale.

## Package Map

| Path | Owns | Rules |
|---|---|---|
| `api/widget/v1` | contract and generated stubs | [grpc-services.md](../../services/grpc-services.md) |
| `internal/api/grpc/layers.go` | cross-cutting steps for unary calls and streams | [grpc-services.md](../../services/grpc-services.md) |
| `internal/api/grpc/errors.go` | domain error to status code and detail | [grpc-services.md](../../services/grpc-services.md) |
| `internal/api/grpc/tls.go` | TLS and mutual TLS | [grpc-services.md](../../services/grpc-services.md) |
| `internal/runtime` | start, drain, shutdown order | [context-and-concurrency.md](../../foundations/context-and-concurrency.md) |
| the other packages | the same as in exampleservice | [its package map](../exampleservice/README.md#package-map) |

## Points To Copy

- One `layer` serves unary calls and streams. A new stream cannot miss authentication, the access log or recovery.
- Only the health service skips authentication. It gives the same answer as `/readyz`.
- The server refuses a call above its limit, and ends a stream at its own deadline.
- The stub generators stay in the application `go.mod`, so the stubs always match the linked protobuf runtime. `buf` is in `tools/go.mod`.

## Not Included

- An idempotency key for `CreateWidget`. A retry after a lost response returns `ALREADY_EXISTS`. When a call must be safe to repeat, add a request ID field and use the transaction of [add-idempotent-write.md](../../recipes/add-idempotent-write.md).
