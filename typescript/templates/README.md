# Templates

Copy these files into a new repository, rename encoded destinations, replace every `<PLACEHOLDER>`, remove shape-specific blocks that do not apply, run `npm install` to create the lockfile, then make `npm run verify` green.

## Filename Convention

A filename may encode its destination when the literal name would be awkward in this documentation repository. Remove `.txt` and expand hyphens as shown below. `github-workflows-ci.yml`, for example, becomes `.github/workflows/ci.yml`; `src-main.ts.txt` becomes `src/main.ts`.

## Version Homes

Each exact version has one home. Prose links here. See [track current stable versions](../../platform/decisions/0002-current-stable-versions.md).

| Version | Home |
|---|---|
| npm packages | `package.json` and `package-lock.json` |
| Node.js | `.nvmrc`; the Dockerfile base image and `engines` follow it |
| PostgreSQL | `docker-compose.yml`; the integration test uses the same tag |
| GitHub Actions | full commit SHA and version comment in each workflow |

Two packages stay behind their newest release or need an override. The reasons:

- `typescript` is the TypeScript 6 API package. See [ADR 0002](../decisions/0002-typescript-7-side-by-side.md).
- `eslint-plugin-jsx-a11y` 6.10.2 declares support up to ESLint 9. The `overrides` entry lets it run on ESLint 10, where its rules work. Remove the entry when the plugin declares support.

## Project Baseline

| Template | Destination | Purpose | Governing doc |
|---|---|---|---|
| [package.json.txt](package.json.txt) | `package.json` | Backend package and canonical scripts. | [Project setup](../foundations/project-setup.md) |
| [tsconfig.json](tsconfig.json) | `tsconfig.json` | Backend NodeNext strict compiler baseline. | [Project setup](../foundations/project-setup.md) |
| [tsconfig.build.json](tsconfig.build.json) | `tsconfig.build.json` | Backend emit without tests. | [Project setup](../foundations/project-setup.md) |
| [tsconfig.frontend.json](tsconfig.frontend.json) | frontend `tsconfig.json` | React/Vite strict compiler baseline. | [Project setup](../foundations/project-setup.md) |
| [check-imports.mjs](check-imports.mjs) | `check-imports.mjs` | Resolve source dependencies and reject cycles and forbidden imports during lint. | [Module design](../foundations/module-design.md) |
| [eslint.config.mjs](eslint.config.mjs) | `eslint.config.mjs` | Typed backend and frontend lint policy. | [Linting](../quality/linting.md) |
| [.prettierrc.json](.prettierrc.json) | `.prettierrc.json` | Formatting policy. | [Linting](../quality/linting.md) |
| [.editorconfig](.editorconfig) | `.editorconfig` | Editor whitespace baseline. | [Style](../foundations/style-and-review.md) |
| [gitignore](gitignore) | `.gitignore` | Generated and local-state exclusions. | [Project setup](../foundations/project-setup.md) |
| [.nvmrc](.nvmrc) | `.nvmrc` | Exact Node runtime. | [Project setup](../foundations/project-setup.md) |
| [.dockerignore](.dockerignore) | `.dockerignore` | Image build context exclusions. | [Deployment](../operations/deployment.md) |
| [.env.example](.env.example) | `.env.example` | Safe configuration names. | [Configuration](../foundations/configuration.md) |
| [vitest.config.mjs](vitest.config.mjs) | `vitest.config.mjs` | Vitest backend configuration. | [Testing](../quality/testing.md) |
| [vitest.integration.config.mjs](vitest.integration.config.mjs) | `vitest.integration.config.mjs` | Vitest PostgreSQL integration project. | [Testing](../quality/testing.md) |
| [src-main.ts.txt](src-main.ts.txt) | `src/main.ts` | Thin lifecycle entrypoint. | [Async and cancellation](../foundations/async-and-cancellation.md) |
| [Makefile](Makefile) | `Makefile` | npm script shims. | [CI and release](../operations/ci-and-release.md) |

## Delivery And Team Files

| Template | Destination | Governing doc |
|---|---|---|
| [Dockerfile](Dockerfile) | `Dockerfile` | [Deployment](../operations/deployment.md) |
| [docker-compose.yml](docker-compose.yml) | `docker-compose.yml` | [Database](../services/database.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [CI and release](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [CI and release](../operations/ci-and-release.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [CI and release](../operations/ci-and-release.md) |
| [k8s-deployment.yaml](k8s-deployment.yaml) | `deploy/k8s/deployment.yaml` | [Deployment](../operations/deployment.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<SHORT_TITLE>.md` | [ADRs](../decisions/architecture-decision-records.md) |
| [changelog.md](changelog.md) | `CHANGELOG.md` | [CI and release](../operations/ci-and-release.md) |
| [codeowners.md](codeowners.md) | `.github/CODEOWNERS` | [Handoff](../onboarding-and-handoff.md) |
| [project-readme.md](project-readme.md) | `README.md` | [Project setup](../foundations/project-setup.md) |
| [project-agents.md](project-agents.md) | `AGENTS.md` | [Handbook contract](../AGENTS.md) |
| [project-contributing.md](project-contributing.md) | `CONTRIBUTING.md` | [Git workflow](../foundations/git-workflow.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [PR review](../checklists/pr-review.md) |
| [runbook.md](runbook.md) | `docs/runbook.md` | [Operability](../operations/operability.md) |
| [security-policy.md](security-policy.md) | `SECURITY.md` | [Security](../operations/security.md) |

These are fill-in skeletons, not generated policy. Project decisions and accepted ADRs override template placeholders.
