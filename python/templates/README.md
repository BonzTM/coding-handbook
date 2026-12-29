# Templates

Files that a new repository copies. A service copies [the reference service](../reference/exampleservice/) first, because its code, Dockerfile, Compose file and settings are already verified together. Then it copies these files over it. `./verify python` does the same and runs the gate on the result.

Follow [the new-project checklist](../checklists/new-project.md) for the commands. Replace every `<placeholder>`. [Platform](../../platform/README.md#point-a-project-at-this-handbook) defines the value of `<HANDBOOK_URL>`.

## Template Index

| Template | Destination | Shapes | Governing document |
|---|---|---|---|
| [pyproject.toml](pyproject.toml) | `pyproject.toml` | all | [project setup](../foundations/project-setup.md), [linting](../quality/linting.md) |
| [Makefile](Makefile) | `Makefile` | all | [CI and release](../operations/ci-and-release.md) |
| [python-version](python-version) | `.python-version` | all | [ADR 0001](../decisions/0001-python-versions.md) |
| [src-app-cli.py.txt](src-app-cli.py.txt) | `src/<app>/cli.py` | CLI | [add CLI command](../recipes/add-cli-command.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | all | [CI and release](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | all | [CI and release](../operations/ci-and-release.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | all | [CI and release](../operations/ci-and-release.md) |
| [k8s-deployment.yaml](k8s-deployment.yaml) | `k8s/deployment.yaml` | service, worker | [deployment](../operations/deployment.md) |
| [k8s-migrate-job.yaml](k8s-migrate-job.yaml) | `k8s/migrate-job.yaml` | with a database | [deployment](../operations/deployment.md) |
| [project-readme.md](project-readme.md) | `README.md` | all | [Python handbook](../README.md) |
| [project-agents.md](project-agents.md) | `AGENTS.md` | all | [agent contract](../AGENTS.md) |
| [project-contributing.md](project-contributing.md) | `CONTRIBUTING.md` | all | [git workflow](../../platform/process/git-workflow.md) |
| [codeowners.md](codeowners.md) | `.github/CODEOWNERS` | all | [git workflow](../../platform/process/git-workflow.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | all | [PR review](../checklists/pr-review.md) |
| [security-policy.md](security-policy.md) | `.github/SECURITY.md` | all | [security](../operations/security.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<slug>.md` | all | [ADRs](../../platform/process/decision-records.md) |
| [changelog.md](changelog.md) | `CHANGELOG.md` | all | [CI and release](../operations/ci-and-release.md) |
| [runbook.md](runbook.md) | `docs/runbook.md` | service, worker | [operability](../../platform/process/operability.md) |

## Version Homes

| Version | Home |
|---|---|
| Python interpreter | [python-version](python-version). The `Dockerfile` repeats it with a digest. |
| packages | `pyproject.toml` and `uv.lock` |
| uv | `[tool.uv].required-version` and the `Dockerfile` |
| pip-audit | `Makefile` |
| PostgreSQL | `docker-compose.yml`. The integration tests read it from there. |
| actions and their tools | the workflow files |
