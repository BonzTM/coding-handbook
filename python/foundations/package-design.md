# Package Design

Which package may import which, and why.

## Default Approach

One distribution with a small import graph. Import Linter enforces the direction, because folder names do not.

### Dependency Direction

| Package | Can import | Must not import |
|---|---|---|
| `main.py` | every adapter | nothing is forbidden, but it contains no business rule |
| `core/` | the standard library and itself | every adapter, `config`, FastAPI, Pydantic, SQLAlchemy, httpx2, OpenTelemetry |
| `api/http/` | `core`, its wire models | `db`, `clients`, `telemetry` |
| `db/` | `core`, `config`, SQLAlchemy | routes and wire models |
| `clients/` | `core`, httpx2 or an SDK | routes and `db` |
| `workers/` | `core`, a broker library | HTTP wire models, ownership of the process |
| `telemetry/` | `config`, OpenTelemetry | business decisions |

`config.py`, `context.py` and `lifecycle.py` hold process-wide values. An adapter can import them, but `core` cannot. [The maintainer reference](../maintainer-reference.md#architecture) says what each package owns.

A route never queries the database or calls another service. A repository contains no transport logic. An adapter that needs another one gets a function from `main.py`.

### Import Contracts

Two contracts in `pyproject.toml` forbid an adapter in `core`, and imports between adapters. `make imports` runs them. A contract names only packages that exist, so extend both when you add a package. Ruff `TID` checks relative imports only.

A circular import is a design defect. Move the `Protocol` to its consumer, split the module, or pass a function. Do not hide the cycle with an import in a function, `TYPE_CHECKING` or `lazy import`. Use `lazy import` only for a measured start-up cost, and never in a library with a floor below 3.15.

### Ports

`core` defines a small `Protocol` for each thing that it needs. An adapter implements it without inheriting.

```python
class WidgetStore(Protocol):
    async def get(self, widget_id: WidgetId) -> Widget | None: ...
```

Define a port only for a real boundary or a test seam. Return concrete domain values.

### Visibility

A leading underscore marks an internal module or name. It is a promise about support, not a security barrier. Every re-export goes into `__all__` and becomes a compatibility promise. mypy rejects an implicit one.

### One Distribution

A second distribution needs its own consumers, versions, owner, release rhythm and compatibility tests, and an ADR. Breaking a cycle or sharing a few functions is not a reason.

## Common Mistakes And Forbidden Patterns

- A framework type in `core`.
- A port for every class, before a second implementation or a test needs it.
- Behavior or broad re-exports in `__init__.py`.
- `utils.py`, `common.py`, `helpers.py` or `base.py`.

## Verification And Proof

```bash
make imports types
```

For each new import, name the owner of the behavior. For each port, name its consumer and its substitute.

Related: [shared constructs](shared-constructs.md), [typing discipline](typing-discipline.md).
