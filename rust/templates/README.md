# Templates

Files to copy into a new Rust repository.

For code, copy a whole [reference project](../reference/) instead. It compiles and passes its gate. The files here cover what a reference does not contain: governance documents, workflows, and manifests. They also include generic copies of the build configuration.

## How To Use

1. Copy the reference that matches your shape.
2. Copy the files you need from the table below to their destinations.
3. Replace every `<placeholder>`. `<app>` is the name of the service crate.
4. Run `make fmt`. New names change the order of imports.
5. Run `make verify`.

## Template Index

| Template | Destination | Rules |
|---|---|---|
| [Makefile](Makefile) | `Makefile` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [Cargo.toml.txt](Cargo.toml.txt) | `Cargo.toml` | [foundations/project-setup.md](../foundations/project-setup.md) |
| [core-Cargo.toml.txt](core-Cargo.toml.txt) | `crates/core/Cargo.toml` | [foundations/crate-and-module-design.md](../foundations/crate-and-module-design.md) |
| [service-Cargo.toml.txt](service-Cargo.toml.txt) | `crates/service/Cargo.toml` | [foundations/crate-and-module-design.md](../foundations/crate-and-module-design.md) |
| [main.rs.txt](main.rs.txt) | `crates/service/src/main.rs` | [foundations/project-setup.md](../foundations/project-setup.md) |
| [shutdown.rs.txt](shutdown.rs.txt) | `crates/service/src/shutdown.rs` | [foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md) |
| [rust-toolchain.toml](rust-toolchain.toml) | `rust-toolchain.toml` | [foundations/project-setup.md](../foundations/project-setup.md) |
| [cargo-config.toml](cargo-config.toml) | `.cargo/config.toml` | [foundations/project-setup.md](../foundations/project-setup.md) |
| [clippy.toml](clippy.toml) | `clippy.toml` | [quality/linting.md](../quality/linting.md) |
| [core-clippy.toml](core-clippy.toml) | `crates/core/clippy.toml` | [quality/linting.md](../quality/linting.md) |
| [deny.toml](deny.toml) | `deny.toml` | [operations/security.md](../operations/security.md) |
| [env.example](env.example) | `.env.example` | [foundations/configuration.md](../foundations/configuration.md) |
| [.editorconfig](.editorconfig) | `.editorconfig` | [foundations/style-and-review.md](../foundations/style-and-review.md) |
| [gitignore](gitignore) | `.gitignore` | [foundations/git-workflow.md](../foundations/git-workflow.md) |
| [Dockerfile](Dockerfile) | `Dockerfile` | [operations/deployment.md](../operations/deployment.md) |
| [.dockerignore](.dockerignore) | `.dockerignore` | [operations/deployment.md](../operations/deployment.md) |
| [docker-compose.yml](docker-compose.yml) | `docker-compose.yml` | [operations/deployment.md](../operations/deployment.md) |
| [k8s-deployment.yaml](k8s-deployment.yaml) | `k8s/deployment.yaml` | [operations/deployment.md](../operations/deployment.md) |
| [k8s-migration-job.yaml](k8s-migration-job.yaml) | `k8s/migration-job.yaml` | [operations/deployment.md](../operations/deployment.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [github-workflows-publish-crate.yml](github-workflows-publish-crate.yml) | `.github/workflows/publish.yml` | [recipes/release-library-version.md](../recipes/release-library-version.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [project-readme.md](project-readme.md) | `README.md` | [README.md](../README.md) |
| [project-agents.md](project-agents.md) | `AGENTS.md` | [AGENTS.md](../AGENTS.md) |
| [project-contributing.md](project-contributing.md) | `CONTRIBUTING.md` | [foundations/git-workflow.md](../foundations/git-workflow.md) |
| [codeowners.md](codeowners.md) | `.github/CODEOWNERS` | [AGENTS.md](../AGENTS.md#change-routing) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [checklists/pr-review.md](../checklists/pr-review.md) |
| [changelog.md](changelog.md) | `CHANGELOG.md` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<slug>.md` | [decisions/architecture-decision-records.md](../decisions/architecture-decision-records.md) |
| [runbook.md](runbook.md) | `docs/runbook.md` | [operations/operability.md](../operations/operability.md) |
| [security-policy.md](security-policy.md) | `.github/SECURITY.md` | [operations/security.md](../operations/security.md) |

Names ending in `.txt` keep Cargo and editors from treating a template as a real package.

## Keeping Copies Equal

`./verify` at the root of this handbook compares these templates with the references. It fails when `clippy.toml`, `rust-toolchain.toml`, the lint tables, or the order of the gate's stages differ. Change them together.

## Where To Go Next

- Starting a repository: [../checklists/new-project.md](../checklists/new-project.md)
- The layout these files fit into: [../foundations/project-setup.md](../foundations/project-setup.md)
