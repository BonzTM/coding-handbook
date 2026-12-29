# Templates

Files that a new project gets. Every file is installed by [new-project.go](new-project.go), which also copies the code of a [reference](../reference/).

## Create A Project

```bash
go run <handbook>/golang/templates/new-project.go \
  -shape http -module github.com/<org>/<repo> -dest <directory>
```

| Shape | Code from |
|---|---|
| `http` | [exampleservice](../reference/exampleservice/) |
| `grpc` | [examplegrpc](../reference/examplegrpc/) |
| `worker` | [exampleworker](../reference/exampleworker/) |
| `cli` | [cmd-cli-main.go.txt](cmd-cli-main.go.txt) |
| `library` | an empty package |

Then follow [checklists/new-project.md](../checklists/new-project.md).

The command replaces `github.com/org/repo`, `<app>`, `<org>`, `<repo>` and `<HANDBOOK_URL>`. It keeps the parts between `# region <feature>` and `# endregion` that the shape needs. You fill the other placeholders. To add a file to an existing project, copy it by hand and do the same.

## Template Index

| Template | Destination | Rules |
|---|---|---|
| [Makefile](Makefile) | `Makefile` | [ci-and-release.md](../operations/ci-and-release.md) |
| [.golangci.yml](.golangci.yml) | `.golangci.yml` | [linting.md](../quality/linting.md) |
| [cmd-cli-main.go.txt](cmd-cli-main.go.txt) | `cmd/<app>/main.go` | [add-cli-command.md](../recipes/add-cli-command.md). Only for a CLI. |
| [Dockerfile](Dockerfile) | `Dockerfile` | [deployment.md](../operations/deployment.md) |
| [.dockerignore](.dockerignore) | `.dockerignore` | [deployment.md](../operations/deployment.md) |
| [docker-compose.yml](docker-compose.yml) | `docker-compose.yml` | [deployment.md](../operations/deployment.md) |
| [k8s-migrate-job.yaml](k8s-migrate-job.yaml) | `k8s/migrate-job.yaml` | [deployment.md](../operations/deployment.md) |
| [k8s-deployment.yaml](k8s-deployment.yaml) | `k8s/deployment.yaml` | [deployment.md](../operations/deployment.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [ci-and-release.md](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [ci-and-release.md](../operations/ci-and-release.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [ci-and-release.md](../operations/ci-and-release.md) |
| [project-readme.md](project-readme.md) | `README.md` | [README.md](../README.md) |
| [project-agents.md](project-agents.md) | `AGENTS.md` | [AGENTS.md](../AGENTS.md) |
| [project-contributing.md](project-contributing.md) | `CONTRIBUTING.md` | [git-workflow.md](../../platform/process/git-workflow.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [pr-review.md](../checklists/pr-review.md) |
| [codeowners.md](codeowners.md) | `.github/CODEOWNERS` | [git-workflow.md](../../platform/process/git-workflow.md) |
| [security-policy.md](security-policy.md) | `.github/SECURITY.md` | [security.md](../operations/security.md) |
| [changelog.md](changelog.md) | `CHANGELOG.md` | [ci-and-release.md](../operations/ci-and-release.md) |
| [runbook.md](runbook.md) | `docs/runbook.md` | [operability.md](../../platform/process/operability.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<title>.md` | [architecture-decision-records.md](../../platform/process/decision-records.md) |
