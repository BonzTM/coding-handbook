# Recipe: Set Up CI Export

For a repository that did not start from [new_project.sh](../checklists/new-project.md). A new project already has the workflows, and starts at step 2. [ci-and-release.md](../operations/ci-and-release.md) has the rules.

## Files To Touch

- `.github/workflows/ci.yml` from [github-workflows-ci.yml](../templates/github-workflows-ci.yml)
- `.github/workflows/release.yml` from [github-workflows-release.yml](../templates/github-workflows-release.yml)
- `verify.sh`, `tools/`, `requirements-dev.txt`, `.gitattributes` and `export_presets.cfg` from [examplegame](../reference/examplegame/README.md)

## Steps

1. Copy the files. Run `./verify.sh` until it passes.
2. Add one preset for each shipping platform. Copy the `[preset.N]` and `[preset.N.options]` blocks, raise `N`, then set `name`, `platform`, `export_path` and the options. The option names are in the class reference of each platform, for example [Windows](https://docs.godotengine.org/en/stable/classes/class_editorexportplatformwindows.html). The Export dialog writes the same file.
3. Add the signing secrets that [Signing](../operations/ci-and-release.md#signing) names for your platforms.
4. Open a pull request. Confirm that CI passes and uploads `build/`.
5. Require the `verify` check on the default branch.

## Invariants

- CI runs `./verify.sh` and no other proof command. The workflows install no other tool.
- Every checkout that imports assets uses `lfs: true`.
- Every action is pinned to a full commit SHA with a version comment.
- No secret is in the repository or a log.

## Proof

- CI is green on a fresh runner.
- A branch with an untyped script fails in the `scripts` stage. Delete the branch.
- The downloaded build starts on its platform.
