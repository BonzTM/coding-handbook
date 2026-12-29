# Templates

Files that a new project gets. [new-project.ps1](new-project.ps1) installs them, and it also copies the code of a [reference](../reference/).

## Create A Project

```powershell
pwsh <handbook>/csharp/templates/new-project.ps1 -Shape http -Name Shop -Repository acme/shop -Destination ~/git/shop
```

| Shape | Starts from |
|---|---|
| `http` | [exampleservice](../reference/exampleservice/README.md): HTTP API with PostgreSQL |
| `grpc` | [examplegrpc](../reference/examplegrpc/README.md): gRPC service |
| `worker` | [exampleworker](../reference/exampleworker/README.md): events, inbox and outbox with PostgreSQL and NATS |
| `library` | one type, one test and the package settings |

The command renames the projects, restores, formats and runs the gate. It ends with a list of placeholders that need a decision. The sample resource keeps its name. Replace it with yours in the first change.

For a command-line tool, start with `library` and follow [add-cli-command.md](../recipes/add-cli-command.md).

Then follow [checklists/new-project.md](../checklists/new-project.md).

## Placeholders

| Placeholder | Value |
|---|---|
| `<App>` | solution and namespace prefix, for example `Shop` |
| `<app>` | the same in lowercase, for images and Kubernetes names |
| `<org>`, `<repo>` | GitHub owner and repository |
| `<HANDBOOK_URL>` | [the handbook at a fixed revision](../../platform/README.md#point-a-project-at-this-handbook) |

A `region` comment marks lines that only some shapes need. The command keeps the right ones.

## Template Index

The command reads the first two columns.

| Template | Destination in a new repo | Governing handbook doc |
|---|---|---|
| [global.json](global.json) | `global.json` | [project-setup.md](../foundations/project-setup.md) |
| [ApiBoundary.targets](ApiBoundary.targets) | `ApiBoundary.targets` | [Dependency direction](../foundations/solution-and-project-design.md#dependency-direction) |
| [Directory.Build.props](Directory.Build.props) | `Directory.Build.props` | [project-setup.md](../foundations/project-setup.md) |
| [Directory.Packages.props](Directory.Packages.props) | `Directory.Packages.props` | [project-setup.md](../foundations/project-setup.md) |
| [nuget.config](nuget.config) | `nuget.config` | [project-setup.md](../foundations/project-setup.md) |
| [.editorconfig](.editorconfig) | `.editorconfig` | [linting.md](../quality/linting.md) |
| [.gitattributes](.gitattributes) | `.gitattributes` | [cross-platform.md](../foundations/cross-platform.md) |
| [gitignore](gitignore) | `.gitignore` | [git-workflow.md](../../platform/process/git-workflow.md) |
| [verify.ps1](verify.ps1) | `verify.ps1` | [ci-and-release.md](../operations/ci-and-release.md) |
| [Makefile](Makefile) | `Makefile` | [ci-and-release.md](../operations/ci-and-release.md) |
| [program-main.cs.txt](program-main.cs.txt) | `src/<App>.Api/Program.cs` | [http-services.md](../services/http-services.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [ci-and-release.md](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [ci-and-release.md](../operations/ci-and-release.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [ci-and-release.md](../operations/ci-and-release.md) |
| [Dockerfile](Dockerfile) | `Dockerfile` | [deployment.md](../operations/deployment.md) |
| [.dockerignore](.dockerignore) | `.dockerignore` | [deployment.md](../operations/deployment.md) |
| [docker-compose.yml](docker-compose.yml) | `docker-compose.yml` | [deployment.md](../operations/deployment.md) |
| [k8s-deployment.yaml](k8s-deployment.yaml) | `k8s/deployment.yaml` | [deployment.md](../operations/deployment.md) |
| [k8s-migrate-job.yaml](k8s-migrate-job.yaml) | `k8s/migrate-job.yaml` | [deployment.md](../operations/deployment.md) |
| [project-readme.md](project-readme.md) | `README.md` | [configuration.md](../foundations/configuration.md) |
| [project-agents.md](project-agents.md) | `AGENTS.md` | [AGENTS.md](../AGENTS.md) |
| [project-contributing.md](project-contributing.md) | `CONTRIBUTING.md` | [git-workflow.md](../../platform/process/git-workflow.md) |
| [codeowners.md](codeowners.md) | `.github/CODEOWNERS` | [AGENTS.md](../AGENTS.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<slug>.md` | [architecture-decision-records.md](../../platform/process/decision-records.md) |
| [changelog.md](changelog.md) | `CHANGELOG.md` | [ci-and-release.md](../operations/ci-and-release.md) |
| [runbook.md](runbook.md) | `docs/runbook.md` | [operability.md](../../platform/process/operability.md) |
| [security-policy.md](security-policy.md) | `.github/SECURITY.md` | [security.md](../operations/security.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [pr-review.md](../checklists/pr-review.md) |

A C# template ends in `.txt`, and `gitignore` has no dot, so that this repository does not use them itself.
