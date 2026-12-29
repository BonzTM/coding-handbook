# Templates

Files for a new repository. A new project starts as a copy of [examplegame](../reference/examplegame/README.md), which already contains the gate, tools, settings and ignore files. This directory adds what the example does not need.

## How To Use

1. Run [new_project.sh](new_project.sh) as [new-project.md](../checklists/new-project.md) describes. It copies the example and each file in the first table to its destination.
2. Replace each `<PLACEHOLDER>`. The value of `<HANDBOOK_URL>` is defined in [platform/README.md](../../platform/README.md#point-a-project-at-this-handbook).

## Template Index

| Template | Destination | Governing doc |
|---|---|---|
| [project-agents.md](project-agents.md) | `AGENTS.md` | [../AGENTS.md](../AGENTS.md) |
| [project-settings-conventions.md](project-settings-conventions.md) | `docs/project-settings.md` | [foundations/project-setup.md](../foundations/project-setup.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [../AGENTS.md](../AGENTS.md) |

An existing repository that does not start from the example also needs these files. They are identical to the files in the example, and `probe_gate.sh` compares them.

| Template | Destination |
|---|---|
| [gitignore.txt](gitignore.txt) | `.gitignore` |
| [gitattributes.txt](gitattributes.txt) | `.gitattributes` |
| [gdlintrc.txt](gdlintrc.txt) | `.gdlintrc` |

When a rule changes in a governing doc, change the template in the same pull request.
