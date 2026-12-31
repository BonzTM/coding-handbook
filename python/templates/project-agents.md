<!-- Copy to AGENTS.md. Replace every <placeholder>. Keep this file short. -->

# AGENTS.md - <project-name> Contract

Handbook: `<HANDBOOK_URL>/AGENTS.md`. The handbook owns the rules. This file adds what is specific to this project. It can strengthen a rule, but not weaken one without an ADR in `decisions/`.

## Purpose

- This project is a <service | worker | CLI | library>: <one-line purpose>.
- `make verify` is the gate. Run it before you say that a change is complete.

## Project Invariants

- <invariant that is specific to this project, or delete this section>

## Change Routing

| If you change... | Start in | Read first |
|---|---|---|
| process start, stop, wiring | `src/<app>/main.py`, `server.py` | [project setup](<HANDBOOK_URL>/foundations/project-setup.md) |
| domain behavior | `src/<app>/core/` | [package design](<HANDBOOK_URL>/foundations/package-design.md) |
| an HTTP endpoint or its contract | `src/<app>/api/http/`, `api/openapi.json` | [add HTTP endpoint](<HANDBOOK_URL>/recipes/add-http-endpoint.md) |
| login, roles, tenancy | `src/<app>/clients/identity.py`, `core/service.py` | [add authentication](<HANDBOOK_URL>/recipes/add-authentication.md) |
| tables or queries | `src/<app>/db/`, `alembic/` | [database](<HANDBOOK_URL>/services/database.md) |
| an outbound call | `src/<app>/clients/` | [add external client](<HANDBOOK_URL>/recipes/add-external-client.md) |
| background work or events | `src/<app>/workers/` | [add background worker](<HANDBOOK_URL>/recipes/add-background-worker.md) |
| a setting | `src/<app>/config.py`, `.env.example`, `README.md`, `k8s/` | [add config key](<HANDBOOK_URL>/recipes/add-config-key.md) |
| a log field, metric or trace | `src/<app>/telemetry/` | [observability](<HANDBOOK_URL>/operations/observability.md) |
| a dependency or tool | `pyproject.toml`, `uv.lock` | [bump dependency](<HANDBOOK_URL>/recipes/bump-dependency.md) |

## Verification

```bash
uv run pytest tests/unit/<area>   # first, the narrow test
make verify                       # then, the gate
make test-integration             # for a change to SQL, migrations or transactions
```

For a change of behavior, also use the running program with the `verify` skill of this project. List what you did not verify. See the [rules of evidence](<HANDBOOK_URL>/../platform/process/agent-verification.md#rules-of-evidence).
