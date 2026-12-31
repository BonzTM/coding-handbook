# New Project Checklist

Bootstrap for a new Python repository. Every shape starts from the verified reference and the templates.

## Decide

- [ ] Run [spec intake](../../platform/process/spec-intake.md). Record the shape, the first features, the defaults and the required ADRs.
- [ ] Choose the handbook ref. See [Point A Project At This Handbook](../../platform/README.md#point-a-project-at-this-handbook).
- [ ] If this is the second service of a product, follow [the suite layout](../../platform/suite.md).

## Start A Service

Prerequisites: Git, GNU Make, Docker with BuildKit and Compose, and uv in the range that `pyproject.toml` requires. uv installs Python.

1. Set `H` to a handbook checkout and `APP` to the import package name. Use lowercase letters, digits and `_`.
2. Copy the reference and rename it.

   ```bash
   H=~/git/coding-handbook APP=orders
   mkdir "$APP" && git -C "$H" archive HEAD:python/reference/exampleservice | tar -x -C "$APP"
   cd "$APP" && git init
   mv src/exampleservice "src/$APP"
   grep -rlI exampleservice . --exclude-dir=.git | xargs sed -i "s/exampleservice/$APP/g"
   ```

3. Copy the templates over it.

   ```bash
   T="$H/python/templates"
   mkdir -p .github/workflows k8s docs decisions
   cp "$T/pyproject.toml" "$T/Makefile" .
   cp "$T/github-workflows-ci.yml" .github/workflows/ci.yml
   cp "$T/github-workflows-release.yml" .github/workflows/release.yml
   cp "$T/dependabot.yml" "$T/pull_request_template.md" .github/
   cp "$T/codeowners.md" .github/CODEOWNERS
   cp "$T/security-policy.md" .github/SECURITY.md
   cp "$T/k8s-deployment.yaml" k8s/deployment.yaml
   cp "$T/k8s-migrate-job.yaml" k8s/migrate-job.yaml
   cp "$T/runbook.md" docs/runbook.md
   cp "$T/project-readme.md" README.md
   cp "$T/project-agents.md" AGENTS.md
   cp "$T/project-contributing.md" CONTRIBUTING.md
   cp "$T/changelog.md" CHANGELOG.md
   grep -rl '<app>' . --exclude-dir=.git | xargs sed -i "s/<app>/$APP/g"
   ```

4. Replace the placeholders in `pyproject.toml`: name, description, license and author.
5. Lock, format and verify. The copy passes before you change any code.

   ```bash
   uv lock && make format openapi
   git add --all
   make verify
   make test-integration
   docker compose up --build --wait
   curl --fail http://127.0.0.1:8080/livez http://127.0.0.1:8080/readyz
   docker compose down --volumes
   ```

6. Replace every remaining placeholder: `grep -rn '<[a-z@A-Z]' --include='*.md' --include='*.y*ml' .`
7. Delete the jobs in both workflows that a service does not use. Their comments name them.
8. Build your first feature beside the orders slice. Then delete the slice. [The reference README](../reference/exampleservice/README.md#package-map) lists its files.

## Start A Worker

Follow the service steps. Then delete the orders HTTP slice and keep the probes, because the platform still checks them. This handbook has no broker consumer to copy. Read [eventing and messaging](../services/eventing-and-messaging.md) first.

## Start A CLI Or Library

1. Create the skeleton.

   ```bash
   H=~/git/coding-handbook APP=tool
   mkdir -p "$APP/src/$APP" "$APP/tests" && cd "$APP" && git init
   T="$H/python/templates"
   cp "$T/pyproject.toml" "$T/Makefile" .
   cp "$T/python-version" .python-version
   cp "$H"/python/reference/exampleservice/{.gitignore,.editorconfig} .
   cp "$T/src-app-cli.py.txt" "src/$APP/cli.py"   # CLI only
   sed -i "s/<app>/$APP/g" pyproject.toml Makefile "src/$APP"/*
   ```

2. Replace the other placeholders in `pyproject.toml`.
3. Empty `dependencies`. Delete `testcontainers`, `"alembic"` in the mypy `files`, and the `openapi` and `run` targets of the `Makefile`.
4. For a CLI, set the script to `<app>.cli:main`. For a library, delete `[project.scripts]`, add `src/<app>/py.typed`, and lower `requires-python` and the mypy `python_version` to [the library floor](../decisions/0001-python-versions.md).
5. Replace both Import Linter contracts. Add the `core` contract again when `core` and an adapter exist.

   ```toml
   [[tool.importlinter.contracts]]
   name = "Modules do not import each other in cycles"
   type = "acyclic_siblings"
   ancestors = ["<app>"]
   ```

6. Add `src/<app>/__init__.py`, a `README.md` and one test.
7. Copy the repository files that apply. Leave out `k8s/` and the runbook.
8. Run `uv lock && make verify`.

## Before The First Release

- [ ] Every placeholder is gone, and unused workflow jobs are deleted.
- [ ] Branch protection requires the CI jobs. It requires a review only if there is a second maintainer.
- [ ] `decisions/0001-*.md` records the baseline and each exception.
- [ ] `HTTP_TRUSTED_PROXIES` names the gateway, and `DATABASE_URL` has `sslmode=verify-full`.
- [ ] `AUTH_ISSUER` and `AUTH_AUDIENCE` point at a real provider, and a start with `AUTH_ENABLED=false` in production fails.

## Verification

```bash
make verify
make test-integration
git status --short
```

- [ ] The project has the parts of [adoption.md](../../platform/process/adoption.md#the-parts). The [verify skill](../../platform/process/agent-verification.md#the-verify-skill) is complete. Its driver passed from a clean checkout, and it failed when the code was broken on purpose.
