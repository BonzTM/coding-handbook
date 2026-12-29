# examplegrpc

A gRPC service in C#. It proves the guidance of [grpc-services.md](../../services/grpc-services.md). The store is in memory on purpose: the [HTTP reference](../exampleservice/README.md) shows PostgreSQL behind the same kind of port.

## Run It

```bash
dotnet run --project src/Orders.Grpc.Api

grpcurl -plaintext localhost:9090 list
grpcurl -plaintext -d '{"external_reference":"ord-1001","customer_id":"cust-42","quantity":3}' \
  localhost:9090 orders.v1.OrdersService/CreateOrder
grpcurl -plaintext -d '{"page_size":2}' localhost:9090 orders.v1.OrdersService/ListOrders
curl -s localhost:8080/readyz
```

Development uses a synthetic local caller, plaintext and reflection. In every other environment, set `Auth__Authority`, `Auth__Audience` and a server certificate. The service does not start without them. [appsettings.json](src/Orders.Grpc.Api/appsettings.json) documents every key.

## Verify It

```bash
pwsh ./verify.ps1
```

There is no integration suite, because the service has no external dependency.

## Map

| Path | What it shows |
|---|---|
| `api/orders/v1/orders.proto` | The contract. The build generates the C# code into `obj/`. Nothing generated is committed. |
| `src/Orders.Grpc.Core/` | Domain without gRPC types. `OrderService` checks the role and the tenant. |
| `src/Orders.Grpc.Api/Grpc/OrdersGrpcExtensions.cs` | The pipeline: request ID, access log, call limit, authentication, authorization, exception mapping |
| `src/Orders.Grpc.Api/Grpc/GrpcErrorMapping.cs` | Domain exceptions to status codes, with `google.rpc.BadRequest` details for each invalid field |
| `src/Orders.Grpc.Api/Grpc/Interceptors/` | The exception boundary for all four call types |
| `src/Orders.Grpc.Api/Grpc/RpcDeadlineGuard.cs` | The server limit for each RPC |
| `src/Orders.Grpc.Api/Auth/`, `Telemetry/`, `Lifecycle/` | The same rules as the HTTP reference |
| `src/Orders.Grpc.Api/Tls/` | TLS and mutual TLS from configuration |
| `tests/Orders.Grpc.UnitTests/` | The real pipeline in process, including a deny test for each call type on a service without its own metadata |

## Transport Security

- `Tls:CertPath` and `Tls:KeyPath` enable TLS. The service does not start when the pair cannot load.
- `Tls:ClientCaPath` also requires a client certificate from that bundle. The certificate store of the machine is ignored.
- `Tls:AllowPlaintext=true` permits plaintext outside Development and Test. Use it only when a mesh encrypts the traffic.
