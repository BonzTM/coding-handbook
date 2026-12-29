# Templates

[new-project.mjs](new-project.mjs) is a tool, not a template. It creates a working project from a reference package and the files below. Follow [the new-project checklist](../checklists/new-project.md).

To add one file to an existing project, copy it to the destination in the index and replace every `<PLACEHOLDER>`.

## Version Homes

Each exact version has one home. Prose links here. See [track current stable versions](../../platform/decisions/0002-current-stable-versions.md).

| Version | Home |
|---|---|
| npm packages | `package.json` and `package-lock.json` |
| Node.js | `.nvmrc`; the Dockerfile base image and `engines` follow it |
| PostgreSQL | `docker-compose.yml`; the integration tests use the same tag |
| GitHub Actions | full commit SHA and version comment in each workflow |

Some pins differ from the newest release on purpose:

- `typescript` is the TypeScript 6 API package. See [ADR 0002](../decisions/0002-typescript-7-side-by-side.md).
- `eslint-plugin-jsx-a11y` declares support up to ESLint 9. In a frontend, the `overrides` entry lets it run on ESLint 10, where its rules work. Remove the entry when the plugin declares support.
- `.npmrc` sets `min-release-age`, so a pin can be up to three days behind the registry.

## Template Index

`docker-compose.yml` includes [local-identity](../reference/exampleservice/local-identity/). Copy that folder with it, and write the name of the service into its audience.

### Tool Files

| Template | Destination | Governing doc |
|---|---|---|
| [package.json.txt](package.json.txt) | `package.json` | [Project setup](../foundations/project-setup.md) |
| [tsconfig.json](tsconfig.json) | `tsconfig.json` | [Project setup](../foundations/project-setup.md) |
| [tsconfig.build.json](tsconfig.build.json) | `tsconfig.build.json` | [Project setup](../foundations/project-setup.md) |
| [check-imports.mjs](check-imports.mjs) | `check-imports.mjs` | [Module design](../foundations/module-design.md) |
| [eslint.config.mjs](eslint.config.mjs) | `eslint.config.mjs` | [Linting](../quality/linting.md) |
| [vitest.config.mjs](vitest.config.mjs) | `vitest.config.mjs` | [Testing](../quality/testing.md) |
| [vitest.integration.config.mjs](vitest.integration.config.mjs) | `vitest.integration.config.mjs` | [Testing](../quality/testing.md) |
| [migrate.mjs](migrate.mjs) | `migrate.mjs` | [Database](../services/database.md) |
| [release-version.mjs](release-version.mjs) | `release-version.mjs` | [CI and release](../operations/ci-and-release.md) |
| [.npmrc](.npmrc) | `.npmrc` | [Security](../operations/security.md) |
| [.prettierrc.json](.prettierrc.json) | `.prettierrc.json` | [Linting](../quality/linting.md) |
| [.prettierignore](.prettierignore) | `.prettierignore` | [Linting](../quality/linting.md) |
| [.editorconfig](.editorconfig) | `.editorconfig` | [Style](../foundations/style-and-review.md) |
| [gitignore](gitignore) | `.gitignore` | [Project setup](../foundations/project-setup.md) |
| [.nvmrc](.nvmrc) | `.nvmrc` | [Project setup](../foundations/project-setup.md) |
| [.dockerignore](.dockerignore) | `.dockerignore` | [Deployment](../operations/deployment.md) |
| [.env.example](.env.example) | `.env.example` | [Configuration](../foundations/configuration.md) |
| [Makefile](Makefile) | `Makefile` | [CI and release](../operations/ci-and-release.md) |
| [src-main.ts.txt](src-main.ts.txt) | `src/main.ts` | [Async and cancellation](../foundations/async-and-cancellation.md) |

A React application takes its tool files from [examplefrontend](../reference/examplefrontend/).

### Delivery And Team Files

| Template | Destination | Governing doc |
|---|---|---|
| [Dockerfile](Dockerfile) | `Dockerfile` | [Deployment](../operations/deployment.md) |
| [docker-compose.yml](docker-compose.yml) | `docker-compose.yml` | [Deployment](../operations/deployment.md) |
| [k8s-migration-job.yaml](k8s-migration-job.yaml) | `deploy/k8s/migration-job.yaml` | [Deployment](../operations/deployment.md) |
| [k8s-deployment.yaml](k8s-deployment.yaml) | `deploy/k8s/deployment.yaml` | [Deployment](../operations/deployment.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [CI and release](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [CI and release](../operations/ci-and-release.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [CI and release](../operations/ci-and-release.md) |
| [codeowners.md](codeowners.md) | `.github/CODEOWNERS` | [Handoff](../../platform/process/handoff.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [PR review](../checklists/pr-review.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<SHORT_TITLE>.md` | [ADRs](../../platform/process/decision-records.md) |
| [changelog.md](changelog.md) | `CHANGELOG.md` | [CI and release](../operations/ci-and-release.md) |
| [project-readme.md](project-readme.md) | `README.md` | [Project setup](../foundations/project-setup.md) |
| [project-agents.md](project-agents.md) | `AGENTS.md` | [Handbook contract](../AGENTS.md) |
| [project-contributing.md](project-contributing.md) | `CONTRIBUTING.md` | [Git workflow](../../platform/process/git-workflow.md) |
| [runbook.md](runbook.md) | `docs/runbook.md` | [Operability](../../platform/process/operability.md) |
| [security-policy.md](security-policy.md) | `SECURITY.md` | [Security](../operations/security.md) |
