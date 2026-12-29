# Recipe: Release A Library Version

Use this to publish a package. A service follows [the release checklist](../checklists/release.md).

## Files To Touch

- `[project].version`, `uv.lock` and `CHANGELOG.md`

## Steps

1. Choose the version from the effect on callers: breaking is major, an addition is minor, a fix is patch.
2. Run `uv version <version>`. Move the `Unreleased` entries under the new heading.
3. Merge the change.
4. Create a signed tag on the merged commit, `git tag --sign v<version>`, and push it. The workflow refuses a tag that differs from the package version.
5. The workflow runs the gate, builds both artifacts, imports each one in isolation, and publishes with Trusted Publishing and attestations.
6. Install the published version in an empty environment and import it.

## Invariants To Preserve

- The build uses `--no-sources`. Otherwise a `[tool.uv.sources]` entry hides a dependency that nobody else can install.
- The job that can publish runs no project code.
- No long-lived PyPI token exists.
- The wheel contains `py.typed`, and no tests or secrets.
- Every supported Python minor passed the gate.

## Proof

```bash
uv build --no-sources
python -m zipfile --list dist/*.whl
```
