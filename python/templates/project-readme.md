<!-- Copy to README.md. Replace every <placeholder>. Delete rows that do not apply. -->

# <project-name>

<one-line statement of purpose and consumers.>

- **Shape:** <service | worker | CLI | library>
- **Distribution and import package:** `<distribution-name>` / `<app>`
- **Runtime surface:** <HTTP :8080 | queue consumer | CLI | importable library>

## Quickstart

```bash
docker compose up --wait
curl --fail http://127.0.0.1:8080/readyz
```

To run from source:

```bash
cp .env.example .env
docker compose up --wait postgres
uv run --env-file .env alembic upgrade head
make run
```

`make verify` is the gate. `make test-integration` needs Docker. See [AGENTS.md](AGENTS.md) for routing.

## Configuration

Settings come from the process environment and stop the start when they are invalid. Change this table, `.env.example` and `k8s/` together.

| Key | Required | Default | Secret | Description |
|---|---|---|---|---|
| `APP_ENV` | no | `production` | no | only `development` and `test` relax a security rule |
| `LOG_LEVEL` | no | `info` | no | `debug`, `info`, `warn` or `error` |
| `HTTP_HOST`, `HTTP_PORT` | no | `127.0.0.1`, `8080` | no | containers set the host to `0.0.0.0` |
| `HTTP_TRUSTED_PROXIES` | behind a gateway | `127.0.0.1` | no | addresses or networks whose `X-Forwarded-For` names the client |
| `DATABASE_URL` | yes | none | yes | `postgresql://` URL. `?sslmode=verify-full` is mandatory outside `development` and `test`. Add `sslrootcert=<file>` for a private authority. |
| `AUTH_ENABLED` | no | `true` | no | `false` is refused outside `development` and `test` |
| `AUTH_ISSUER`, `AUTH_AUDIENCE` | with authentication | none | no | OpenID Connect issuer and this service's audience |
| `AUTH_JWKS_URL` | no | from the issuer | no | key address of a provider without a discovery document |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | no | none | no | without it, the service exports nothing |
| `<KEY>` | `<yes/no>` | `<default>` | `<yes/no>` | `<purpose>` |

## Architecture

<two or three sentences on the main flow and boundaries.>

Decisions are in [decisions/](decisions/).

## Deploy

1. Apply `k8s/migrate-job.yaml` with the new release name and digest. Wait for it.
2. Apply `k8s/deployment.yaml` with the same digest.
3. To roll back, apply the previous digest. The schema stays compatible with it.

Operation and alerts: `docs/runbook.md`.

## Ownership

- **Owners:** [CODEOWNERS](.github/CODEOWNERS)
- **Contact and on-call:** <channel and policy>
