# New Project Checklist

From an empty directory to a service that builds, tests and runs.

## Before The Code

- [ ] The [spec intake](../../platform/process/spec-intake.md) is complete. The shape is http, grpc, worker, cli or library.
- [ ] For more than one service, the repository has the layout of the [suite contract](../../platform/suite.md). Run the steps below for each service.

## Create

- [ ] Run the generator. It copies the reference and the templates, and replaces the names.

  ```bash
  go run <handbook>/golang/templates/new-project.go \
    -shape http -module github.com/<org>/<repo> -dest <directory>
  cd <directory> && make verify
  ```

  For a service of a suite, name its directory in the module path, for example `github.com/<org>/<repo>/services/orders`, with `-dest <root>/services/orders`. The generator then puts its workflows into the root of the repository. The other files of `.github/` exist once in the root. Add the directory of the service to `dependabot.yml`.
- [ ] Commit this state before you change it. The next diff then shows only your work.

## Replace The Example

- [ ] Replace the widget or catalog domain: `internal/core`, `internal/db`, the transport and the contract in `api/`. Change one use case at a time, and keep the gate green.
- [ ] Replace the example migrations. Start again at `00001`.
- [ ] A gRPC service that stores data has `internal/db` and the `-migrate` mode of the HTTP reference. Then remove the rule in `internal/config` that refuses production.
- [ ] Remove what the project does not use. Dead example code misleads the next reader.

## Fill In

- [ ] Find every placeholder: `grep -rnE '<[A-Za-z][^<>]*>' --include='*.md' --include='*.y*ml' --include=CODEOWNERS . .github`
- [ ] `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, `docs/runbook.md`, `.github/SECURITY.md` and `.github/CODEOWNERS` describe this project.
- [ ] `k8s/` names the real identity provider, collector and network peers.
- [ ] `LICENSE` exists.
- [ ] `decisions/0001-*.md` records the choices of the intake that differ from a default, and the revision of the handbook.

## Repository Settings

- [ ] `main` accepts only pull requests with a green CI. It requires an approval only when there is a second maintainer.
- [ ] Secret scanning, push protection and private vulnerability reporting are on.
- [ ] The release job can write packages.

## Verification

- [ ] `make verify` exits 0 in a new clone, and `git status` is clean after it.
- [ ] `make integration` exits 0 with `TEST_DATABASE_URL`.
- [ ] `docker compose up --build --wait` exits 0. `/livez` and `/readyz` return 200.
- [ ] A start with `APP_ENV=production` and no other setting fails and names the required keys.
- [ ] The project has the parts of [adoption.md](../../platform/process/adoption.md#the-parts). The [verify skill](../../platform/process/agent-verification.md#the-verify-skill) is complete. Its driver passed from a clean checkout, and it failed when the code was broken on purpose.
- [ ] CI is green for the first pull request.
