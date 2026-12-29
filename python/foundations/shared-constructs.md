# Shared Constructs

The reusable parts of a service, and their owners.

## Default Approach

Each part has one owner and a narrow contract. [The reference](../reference/exampleservice/) has all of them.

| Construct | Owns | It must not become |
|---|---|---|
| `main.py` | wiring and lifetime of resources | a place for business rules |
| `config.py` | settings | a global object |
| `lifecycle.py`, `server.py` | started, draining and failed states; the signal | a service locator |
| `api/http/middleware.py`, `problems.py` | the request envelope and errors | route-specific logic |
| `clients/http.py` | bounded response reading | a universal client that hides retry rules |
| `clients/metrics.py` | calls, duration and retries of a dependency | a second HTTP instrumentation |
| `clients/identity.py` | token checks and the key cache | an authorization layer |
| `db/engine.py` | engine, sessions, `transaction()` | a generic repository |
| `db/idempotency.py` | claims, stored responses, retention | domain persistence |
| `telemetry/` | log format, audit, readiness, OpenTelemetry | a wrapper around every call |
| `workers/polling.py` | the supervised loop | domain work |
| `tests/fakes.py`, `tests/conftest.py` | fakes and the HTTP harness | hidden assertions |

- Pass dependencies through constructors. A long constructor call shows the real graph. Group arguments only when they share one lifetime.
- Name a module for what it owns. A second caller alone does not justify a shared module. Split a module when it gets a second owner.
- Copy a construct to a new project. Do not publish it as a library until two teams need to release it separately.

## Common Mistakes And Forbidden Patterns

- `utils.py`, `common.py`, `helpers.py` or `base.py`.
- A global client, engine or settings object.
- A telemetry import in `core`.

## Verification And Proof

```bash
make imports
```

A reader finds the owner of each resource in `main.py`.

Related: [package design](package-design.md).
