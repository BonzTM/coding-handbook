<!--
Destination: README.md at the repository root. When you copy it by hand, delete
the regions that the project does not need, and the region comments. The table
of configuration keys is mandatory.
-->

# <project-name>

<One sentence: what this project does, and for whom.>

## Run It

Install PowerShell 7 and the .NET SDK that [global.json](global.json) names.

<!-- region http -->
```bash
docker compose up --build
curl -s localhost:8080/readyz
```
<!-- endregion -->
<!-- region grpc -->
```bash
dotnet run --project src/<App>.Api
grpcurl -plaintext localhost:9090 list
```
<!-- endregion -->
<!-- region worker -->
```bash
docker compose up --build
curl -s localhost:8080/readyz
```
<!-- endregion -->
<!-- region package -->
```bash
dotnet add package <App>
```
<!-- endregion -->

Development uses a synthetic local caller, so requests need no token.

## Verify It

```bash
pwsh ./verify.ps1                # offline
pwsh ./verify.ps1 -Integration   # with real dependencies; needs Docker
```

<!-- region image -->
## Configuration

`appsettings.json` holds the defaults. An environment variable replaces a key: `Auth:Audience` becomes `Auth__Audience`. A missing or invalid value stops the start. Change this table together with the key.

| Key | Required | Default | Secret | Meaning |
|---|---|---|---|---|
| `ASPNETCORE_ENVIRONMENT` | no | `Production` | no | Only `Development` and `Test` relax a security rule. |
| `Logging__LogLevel__Default` | no | `Information` | no | Audit records ignore it. |
<!-- region database -->
| `ConnectionStrings__Default` | yes | | yes | PostgreSQL. Outside `Development` and `Test`, it needs `SSL Mode=VerifyFull`. |
<!-- endregion -->
<!-- region auth -->
| `Auth__Authority` | yes | | no | Issuer of the access tokens. |
| `Auth__Audience` | yes | | no | The name of this service in the tokens. |
| `Auth__JwksUrl` | no | | no | Address of the signing keys, when this process cannot reach the issuer under its own name. |
| `TrustedProxies__Networks__0` | behind a proxy | | no | Network of the proxy, for example `10.0.0.0/8`. Without it, every client has the address of the proxy. |
| `Server__KeepAliveTimeout` | no | `00:02:00` | no | Longer than the idle timeout of the proxy. |
<!-- endregion -->
<!-- region http -->
| `Server__RequestTimeout` | no | `00:00:10` | no | Longest time for one request. |
| `Server__MaxConcurrentRequests` | no | `200` | no | More requests in progress get 503. Size it with a load test. |
| `Server__DrainDelay` | no | `00:00:05` | no | `/readyz` returns 503 and the listener still accepts. |
| `Server__InFlightTimeout` | no | `00:00:15` | no | Time for accepted requests after the listener closes. |
<!-- endregion -->
<!-- region grpc -->
| `Server__MaxRpcDuration` | no | `00:00:10` | no | Longest time for one RPC. |
| `Server__MaxConcurrentCalls` | no | `200` | no | More calls in progress get `RESOURCE_EXHAUSTED`. Size it with a load test. |
| `Server__MaxConnections` | no | `1000` | no | Connections for each port. |
| `Tls__CertPath`, `Tls__KeyPath` | yes | | no | Server certificate. `Tls__AllowPlaintext=true` replaces it behind a mesh. |
<!-- endregion -->
<!-- region broker -->
| `Broker__Servers` | yes | | no | NATS addresses with `tls://`, without credentials. |
| `Broker__CredentialsFile` | yes | | no | Path of the mounted credentials file. |
<!-- endregion -->
| `OTEL_SERVICE_NAME` | no | in the code | no | Name in logs, traces and metrics. |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | no | | no | Collector. Without it, the process exports nothing. |

## Operate It

Read the [runbook](docs/runbook.md). The release workflow publishes an image for each `v*` tag, and prints the digest to deploy.
<!-- region database -->
Run `k8s/migrate-job.yaml` to completion before you apply `k8s/deployment.yaml`.
<!-- endregion -->

<!-- endregion -->
## Contribute

Read [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md). Questions: <contact>.
