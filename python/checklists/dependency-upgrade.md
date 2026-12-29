# Dependency Upgrade Checklist

The recurring review of packages, tools, the interpreter and images. For one update, follow [bump dependency](../recipes/bump-dependency.md).

## Queue

- [ ] Somebody reads the Dependabot pull requests every week. No ignored queue grows.
- [ ] A security update does not wait for the weekly batch.
- [ ] Small updates share a pull request only when the lock diff stays readable.
- [ ] A major version, the interpreter, the build backend and a lint or type policy each get their own pull request.

## Each Update

- [ ] The release notes were read for breaking changes, deprecations, the Python floor, types and operation.
- [ ] `uv.lock` was changed by uv, not by hand. Every direct change and important transitive change has an explanation.
- [ ] An unrelated package, source or resolution change was rejected.
- [ ] No Git branch, local path, unknown index or credential entered `pyproject.toml` or `uv.lock`.
- [ ] Code, settings, documents and tests match the new behavior.

## Interpreter And Tools

- [ ] The interpreter follows [ADR 0001](../decisions/0001-python-versions.md). `.python-version`, both `Dockerfile` stages and the digest moved together.
- [ ] Every compiled package has a wheel for the interpreter and the platforms of the project.
- [ ] uv, Ruff, mypy, pytest, Import Linter, pip-audit, the build backend, the actions and the images were reviewed too.
- [ ] New diagnostics are fixed, or suppressed on one line with a reason. No rule was turned off for the update.

## Verification

```bash
make verify
make test-integration
docker compose up --build --wait
git diff pyproject.toml uv.lock
```

- [ ] An update by a bot passed the same gate.
- [ ] A security exception names the reachable code, an owner and an end date.
- [ ] A major or interpreter change has a rollout, a rollback and a changelog entry.
