# Recipe: Bump A Dependency

Use this for a direct update, or to review an update pull request.

## Files To Touch

- `pyproject.toml` and `uv.lock`
- the adapter that uses the package, and its tests
- an ADR for a new major version that changes a default

## Steps

1. Read the release notes and advisories. Look for a new Python floor and removed names. For a new major version, answer [the approval questions](../decisions/framework-selection.md#approval-questions) again: maintenance, license, types and transitive packages.
2. Run `uv add '<package>==<version>'` for a direct package. Without a version, uv keeps the existing pin and still exits 0. Run `uv lock --upgrade-package <package>` for a transitive one. To remove a package, run `uv remove <package>`, then delete its imports, settings, extras, and mypy and Ruff exceptions.
3. Read `git diff pyproject.toml uv.lock`. Explain every direct change and each new transitive package.
4. Move packages of one family together: the OpenTelemetry API, SDK and exporter, or `grpcio` with its tools and stubs.
5. For the interpreter, change `.python-version`, both `Dockerfile` tags and their digest. Check that the compiled packages have wheels.
6. For PostgreSQL, change `docker-compose.yml`. A new major cannot read the old volume.
7. Run the gate and the integration suite.

## Invariants To Preserve

- Each version has [one home](../templates/README.md#version-homes).
- A gate is never relaxed to accept an update.
- `httpx` does not enter the lock without a recorded reason. See [ADR 0002](../decisions/0002-httpx2.md).

## Proof

```bash
make verify
make test-integration
docker compose up --build --wait
```
