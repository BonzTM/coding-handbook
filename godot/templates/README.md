# Templates

A new project is a copy of [examplegame](../reference/examplegame/README.md), which has the gate, tools, settings and ignore files. This directory adds what the example does not need. [new_project.sh](new_project.sh) copies both. [new-project.md](../checklists/new-project.md) has the steps.

Replace each `<PLACEHOLDER>`. [platform/README.md](../../platform/README.md#point-a-project-at-this-handbook) defines the value of `<HANDBOOK_URL>`.

## Index

| Template | Destination | Rules |
|---|---|---|
| [project-agents.md](project-agents.md) | `AGENTS.md` | [../AGENTS.md](../AGENTS.md) |
| [project-readme.md](project-readme.md) | `README.md` | [spec-intake.md](../../platform/process/spec-intake.md) |
| [project-settings-conventions.md](project-settings-conventions.md) | `docs/project-settings.md` | [foundations/project-setup.md](../foundations/project-setup.md) |
| [github-workflows-ci.yml](github-workflows-ci.yml) | `.github/workflows/ci.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [github-workflows-release.yml](github-workflows-release.yml) | `.github/workflows/release.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [adr-template.md](adr-template.md) | `decisions/NNNN-<title>.md` | [decisions/README.md](../decisions/README.md) |
| [dependabot.yml](dependabot.yml) | `.github/dependabot.yml` | [operations/ci-and-release.md](../operations/ci-and-release.md) |
| [pull_request_template.md](pull_request_template.md) | `.github/pull_request_template.md` | [../AGENTS.md](../AGENTS.md) |

A repository that did not start from the example also needs these. They are identical to the files in the example, and `probe_gate.sh` compares them.

| Template | Destination |
|---|---|
| [gitignore.txt](gitignore.txt) | `.gitignore` |
| [gitattributes.txt](gitattributes.txt) | `.gitattributes` |
| [gdlintrc.txt](gdlintrc.txt) | `.gdlintrc` |
