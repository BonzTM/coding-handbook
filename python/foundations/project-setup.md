# Project Setup

Repository shape, packaging and entrypoints of a Python project.

## Default Approach

One repository holds one distribution: one import package under `src/`, tests outside it. [The new-project checklist](../checklists/new-project.md) has the commands. [The reference](../reference/exampleservice/) is the shape.

### Tree

```text
pyproject.toml  uv.lock  .python-version  Makefile
Dockerfile  docker-compose.yml  .env.example
src/<app>/
  __main__.py     # main(): settings, logging, server
  main.py         # composition root: create_app()
  server.py  lifecycle.py  config.py
  core/  api/http/  clients/  db/  telemetry/  workers/
alembic/          # migrations
api/              # published contracts: openapi.json, *.proto
tests/unit/       # mirrors src/<app>/, offline
tests/integration/
```

The `src/` layout [stops tests from importing the checkout](https://packaging.python.org/en/latest/discussions/src-layout-vs-flat-layout/) in place of the installed package.

### pyproject.toml

- `[project]` holds PEP 621 metadata, `requires-python`, dependencies and `[project.scripts]`.
- `[build-system]` selects `uv_build`. Hatchling needs an ADR that names a build hook or layout that `uv_build` cannot express.
- `[tool.*]` holds the policy of Ruff, mypy, pytest, coverage and Import Linter. Do not add tool dotfiles.
- [ADR 0001](../decisions/0001-python-versions.md) sets the Python floor of each shape.
- `[tool.uv].required-version` is a minor range. An exact pin stops one developer from working on two projects.

### uv Owns The Workflow

- `uv add` and `uv lock` change the lock on purpose. `uv lock --check` proves that it is current.
- CI and the gate use `uv sync --frozen`.
- Do not use `pip install`, Poetry state or a hand-written requirements file.
- An application commits `uv.lock`. A library commits it for development, and its metadata keeps ranges for consumers.

### Entrypoints Stay Thin

`[project.scripts]` and `python -m <app>` call the same synchronous `main()`. It loads settings, configures logging, builds the server and runs it.

`create_app(settings, lifecycle)` builds every resource without I/O and returns the application. Its lifespan runs workers and closes resources. No module opens a connection, reads a setting or configures logging on import.

## Common Mistakes And Forbidden Patterns

- A flat layout, `setup.py`, or metadata in two files.
- An application lock that is missing or stale, or CI that resolves dependencies.
- Business rules in `__main__.py` or `main.py`.
- A module-level `app` object.

## Verification And Proof

```bash
make verify
uv build
```

The wheel contains only the package. The installed command and `python -m <app>` both start.

Related: [package design](package-design.md), [CI and release](../operations/ci-and-release.md).
