# Recipe: Set Up CI Export

Use this to give a repository its first green pipeline. The policy is in [ci-and-release.md](../operations/ci-and-release.md).

## Files To Touch

- `.github/workflows/ci.yml` from [github-workflows-ci.yml](../templates/github-workflows-ci.yml)
- `.github/workflows/release.yml` from [github-workflows-release.yml](../templates/github-workflows-release.yml)
- `verify.sh`, `tools/`, `requirements-dev.txt`, `.gitattributes` and `export_presets.cfg` from [examplegame](../reference/examplegame/README.md), if the project did not start from it

## Steps

1. Run `./verify.sh` locally until it passes.
2. Add one preset for each shipping platform. Copy the `[preset.N]` and `[preset.N.options]` blocks, raise `N`, then set `name`, `platform`, `export_path` and the options. The option names are in the class reference of each platform, for example `docs.godotengine.org/en/stable/classes/class_editorexportplatformwindows.html`. The Export dialog writes the same file.
3. Copy both workflows. Install no other tool in them.
4. Add the signing secrets that [Signing](../operations/ci-and-release.md#signing) names for your platforms.
5. Open a pull request. Confirm that CI passes and uploads `build/`.
6. Require the `verify` check on the default branch.

## Invariants To Preserve

- CI runs `./verify.sh` and no other proof command.
- Every checkout that imports assets uses `lfs: true`.
- Every action is pinned to a full commit SHA with a version comment.
- No secret is in the repository or a log.

## Proof

- CI is green on a fresh runner.
- A branch with an untyped script fails in the `scripts` stage. Delete the branch.
- The downloaded build starts on its platform.
