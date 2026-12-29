<!-- Fill each <placeholder>. Then delete this comment. -->

# Contributing To <app>

This project follows the [Rust handbook](<HANDBOOK_URL>/README.md).

## Set Up

```bash
git clone https://github.com/<org>/<repo>.git
cd <repo>
make verify
```

You need `rustup`. It installs the toolchain of `rust-toolchain.toml`. The Makefile installs its other tools into `.tools/` on first use.

## Change

1. Create a branch from `main`: `feature/<topic>`, `fix/<topic>`, `chore/<topic>` or `bug/<topic>`.
2. Make one change. Put a refactor in its own pull request.
3. Add a test that fails without the change.
4. Run `make verify`.
5. Open a pull request. Its title is a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/) subject, because the squash merge uses it.

`main` accepts a pull request when the gate passes. When the project has a second maintainer, a person other than the author must also approve. The full rules are in [git-workflow.md](<HANDBOOK_URL>/../platform/process/git-workflow.md) and the [definition of done](<HANDBOOK_URL>/checklists/feature-definition-of-done.md).

## Report

- Bug or request: <issue tracker>
- Vulnerability: do not open an issue. Follow the [security policy](.github/SECURITY.md).
