# exampleservice

A complete HTTP service on PostgreSQL. It manages orders and proves the guidance and the templates of the C# handbook on real code.

## Run It

```bash
docker compose up --build            # PostgreSQL, one migration job, the service on port 8080
```

To run it on the host:

```bash
docker compose run --build --rm migrate   # starts PostgreSQL and applies the migrations
dotnet run --project src/Orders.Api       # as Development, from Properties/launchSettings.json
```

Development uses a synthetic local caller, so these requests need no token:

```bash
curl -s localhost:8080/readyz

curl -s -XPOST localhost:8080/orders \
  -H 'Content-Type: application/json' \
  -H "Idempotency-Key: $(uuidgen)" \
  -d '{"externalReference":"ord-1001","customerId":"cust-42","quantity":3,"total":{"amountMinor":1999,"currency":"USD"}}'

curl -s 'localhost:8080/orders?pageSize=2'

curl -s -XPUT localhost:8080/orders/<id> \
  -H 'Content-Type: application/json' \
  -d '{"quantity":5,"status":"confirmed","expectedVersion":<version>}'
```

To test with real tokens, start the [local identity provider](../../../platform/local-identity/README.md) and this service with its issuer:

```bash
Auth__Enabled=true Auth__Authority=http://localhost:8090/realms/suite Auth__Audience=orders \
  dotnet run --project src/Orders.Api
```

Every other environment needs `ConnectionStrings__Default`, `Auth__Authority` and `Auth__Audience`. The service does not start without them. [appsettings.json](src/Orders.Api/appsettings.json) documents every key.

## Verify It

```bash
pwsh ./verify.ps1                # offline
pwsh ./verify.ps1 -Integration   # with a PostgreSQL container; needs Docker
```

After an intended contract change, run the unit tests with `UPDATE_GOLDEN=1`. Review the diff of `api/openapi.json` and `TestData/` like an API change.

## Map

| Path | What it shows | Guidance |
|---|---|---|
| `src/Orders.Core/` | Aggregate, money, typed IDs, ports. `OrderService` checks the role and the tenant. | [data-modeling.md](../../foundations/data-modeling.md), [security contract](../../../platform/security.md) |
| `src/Orders.Infrastructure/Data/` | Mapping, snake_case names, migrations, keyset pagination, `xmin` as the version | [database.md](../../services/database.md) |
| `src/Orders.Infrastructure/Data/Idempotency/` | Claim, write and response in one transaction; deletion of expired records | [add-idempotent-write.md](../../recipes/add-idempotent-write.md) |
| `src/Orders.Api/Program.cs`, `Middleware/`, `TrustedProxies.cs` | Composition root, middleware order, concurrency limit, proxy trust | [http-services.md](../../services/http-services.md) |
| `src/Orders.Api/Errors/` | One error format for domain, validation and framework failures | [HTTP contract](../../../platform/http-contract.md#errors) |
| `src/Orders.Api/Contracts/`, `Json/`, `OpenApi/`, `api/` | Wire types, their formats and the committed OpenAPI document | [serialization.md](../../foundations/serialization.md) |
| `src/Orders.Api/Auth/` | Token validation, signing-key cache, fallback policy, secure start | [security.md](../../operations/security.md) |
| `src/Orders.Api/Lifecycle/` | Probes, drain and shutdown budgets | [deployment.md](../../operations/deployment.md) |
| `src/Orders.Api/Telemetry/` | JSON logs, audit records, metrics, traces, and the filters that keep data out of them | [observability.md](../../operations/observability.md) |
| `db/roles.sql` | The second database user: the application cannot change the schema | [deployment.md](../../operations/deployment.md#production-migrations) |
| `ApiBoundary.targets` | Compiles the API without Infrastructure, so an endpoint can use Core ports only | [project-setup.md](../../foundations/project-setup.md) |
| `tests/Orders.UnitTests/` | The real host with fakes behind the ports, and the [platform fixtures](../../../platform/fixtures/README.md) | [testing.md](../../quality/testing.md) |
| `tests/Orders.UnitTests/Recipes/` | Samples of the handbook that this service does not need: external client, worker loop, cache, addresses from a user. A new project does not get them. | [recipes](../../recipes/README.md) |
| `tests/Orders.IntegrationTests/` | Lost commits, parallel duplicates, a real deadlock, readiness | [testing.md](../../quality/testing.md) |

## Limits

- One service instance limits each caller and its own requests in progress. Several replicas multiply the limits.
- The service has no outbox. The [worker reference](../exampleworker/README.md) shows events.
