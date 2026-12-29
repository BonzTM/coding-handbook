<!-- Copy to CONTRIBUTING.md. Replace every <placeholder>. -->

# Contributing To <project-name>

This repository follows the [Python handbook](<HANDBOOK_URL>/README.md).

## Setup

```bash
git clone <repo-url>
cd <repo-directory>
make verify
make test-integration   # needs Docker
```

## Branches, Commits And Pull Requests

- Branch from `main`. Use `feature/`, `fix/`, `chore/` or `bug/`.
- Use a [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) title. The squash merge makes it the commit subject.
- State the reason, the compatibility effect and the operational effect in the body.
- Merge after CI is green. If the project has a second maintainer, that person approves first.

## Definition Of Done

- Tests prove the behavior and its failure paths.
- Contracts, settings, migrations, operator documents and `CHANGELOG.md` change with the code.
- A new dependency has a reason and a reviewed `uv.lock` diff.

## Where To File Issues

- Bugs and features: <issue-tracker-url>
- Security: follow [SECURITY.md](<repo-url>/blob/main/.github/SECURITY.md). Never open a public issue.
