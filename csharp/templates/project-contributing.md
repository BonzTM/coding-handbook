<!--
Destination: CONTRIBUTING.md at the repository root.
-->

# Contributing To <project-name>

The rules are in the [C# handbook](<HANDBOOK_URL>/README.md). [AGENTS.md](AGENTS.md) says which page each change needs.

## Set Up

1. Install PowerShell 7, Docker, and the .NET SDK that [global.json](global.json) names.
2. Clone the repository.
3. Run `pwsh ./verify.ps1`.

## Change Something

1. Create a branch from `main`: `feature/`, `fix/`, `chore/` or `bug/`, and a short name.
2. Make one change. Add a test that fails without it.
3. Run `pwsh ./verify.ps1`. Run it with `-Integration` when the change touches the database, the broker or the host.
4. Update the configuration table of the [README](README.md) and the [changelog](CHANGELOG.md) when an operator must know.
5. Open a pull request. Its title is a [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) subject, because the squash merge uses it.

A pull request needs a green CI run. When the project has a second maintainer, it also needs an approval from someone who did not write it.

## Report Something

- Bugs and ideas: <issue tracker>
- Security: do not open an issue. Follow the [security policy](.github/SECURITY.md).
- A change of an architecture decision: write an [ADR](<HANDBOOK_URL>/decisions/architecture-decision-records.md) first.
