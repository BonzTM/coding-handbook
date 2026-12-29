# exampleservice

A Fastify and PostgreSQL service that follows the [platform contract](../../../platform/AGENTS.md). Its tests prove that the handbook rules work together.

## What It Shows

- `api -> core <- db`, with adapters for authentication, HTTP and lifecycle in `src/lib/`.
- Access tokens checked against the provider's keys. The service refuses to start without authentication outside development and test.
- One error shape for every failure, including unknown paths, wrong methods and malformed JSON.
- Idempotent create: an advisory lock, the write and the stored response share one transaction.
- Shutdown that drains before it cancels.
- Traces and metrics over OTLP. Log records and audit records in the shared format.
- An OpenAPI 3.1 document in [api/openapi.yaml](api/openapi.yaml). A test fails when the routes and the document differ.

## Run It

Start the service, PostgreSQL, a local identity provider and a collector:

```bash
docker compose up --build --wait
```

Get a token, then create a widget. The users are `writer`, `reader` and `fulfillment`.

```bash
TOKEN=$(python3 local-identity/get_token.py writer)

curl -s localhost:8080/widgets \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Idempotency-Key: create-meter-1' \
  -d '{"name":"Meter"}'
```

To run from source, start only the dependencies:

```bash
docker compose up --wait postgres identity
npm ci
cp .env.example .env
npm run build
DATABASE_URL=postgres://migrator:migrator@localhost:5432/app npm run migrate
npm start
```

The migration needs the user that owns the schema. The value on the command line wins over the one in `.env`.

## Configuration

`src/config/index.ts` is the only module that reads the environment. It also passes `OTEL_*` to the OpenTelemetry SDK. Every name that several services share comes from [operations.md](../../../platform/operations.md#configuration-names).

| Key                                                          | Default                            | Meaning                                                                                                    |
| ------------------------------------------------------------ | ---------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `APP_ENV`                                                    | `production`                       | only `development` and `test` relax a security rule                                                        |
| `APP_VERSION`                                                | `0.0.0-dev`                        | set by the image build                                                                                     |
| `HTTP_HOST`, `HTTP_PORT`                                     | `127.0.0.1`, `8080`                | the image sets the host to `0.0.0.0`                                                                       |
| `HTTP_CONCURRENCY`                                           | `100`                              | requests in progress in one replica; above it, the answer is 503 `overloaded`                              |
| `HTTP_TRUSTED_PROXIES`                                       | none                               | comma-separated networks whose `X-Forwarded-For` header is believed; `*` is refused                        |
| `LOG_LEVEL`                                                  | `info`                             | does not affect audit records                                                                              |
| `DATABASE_URL`                                               | required, secret                   | needs `sslmode=verify-full` outside development and test; add `sslrootcert=<path>` for a private authority |
| `DATABASE_TIMEOUT_MS`, `DATABASE_POOL_SIZE`                  | `3000`, `10`                       | limit for one statement; connections for each replica                                                      |
| `AUTH_ENABLED`                                               | `true`                             | `false` is rejected outside development and test                                                           |
| `AUTH_ISSUER`, `AUTH_AUDIENCE`                               | required when authentication is on | provider and this service                                                                                  |
| `AUTH_JWKS_URL`                                              | none                               | replaces discovery from the issuer                                                                         |
| `REQUEST_TIMEOUT_MS`                                         | `10000`                            | request deadline                                                                                           |
| `RATE_LIMIT_PER_MINUTE`                                      | `600`                              | for each caller and replica                                                                                |
| `DRAIN_DELAY_MS`, `IN_FLIGHT_TIMEOUT_MS`, `CLOSE_TIMEOUT_MS` | `5000`, `15000`, `5000`            | shutdown phases; the total must stay under 30 seconds                                                      |
| `OTEL_EXPORTER_OTLP_ENDPOINT`                                | none                               | without it, nothing is exported                                                                            |

## Verify

```bash
npm run verify             # offline tests, except for npm audit
npm run test:integration   # Docker; builds first, then tests dist/ as a process
```

After a deliberate API change, regenerate the document and review the diff:

```bash
npm test -- src/api/openapi.test.ts -u
```

## Known Limits

- The rate limit counts in memory for each replica. A gateway owns the limit for the whole service.
- `pg` cannot cancel a running statement. The statement timeout bounds the wait after a deadline.
- The service publishes no events. [exampleworker](../exampleworker/) shows the outbox relay and the consumer.
