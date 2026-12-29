# Release Checklist

Go through it on the release commit before you push the tag, and again before players get a build. [ci-and-release.md](../operations/ci-and-release.md#release) has the steps.

## Before The Tag

- [ ] `config/version` in `project.godot` has the new version.
- [ ] The changelog has a section for it, with each change of the save format and its effect on old saves.
- [ ] `./verify.sh` is green in CI on this commit.
- [ ] A save of the previous release loads as valid current state. If the format changed, `VERSION` is higher, the migration and the fixture are there, and a save from a future version is refused.
- [ ] Each mobile preset has a higher build number, and its signing key is valid.
- [ ] The plan has time for the review by each store.

## Artifacts

- [ ] The tag `v<MAJOR>.<MINOR>.<PATCH>` started the workflow that built every file. Nobody exported one from the editor.
- [ ] The draft release has an archive for each platform, `sbom.cdx.json`, `SHA256SUMS` and, where available, the attestations.
- [ ] Every build is `--export-release`. `--export-debug` is for internal tests and crash analysis.
- [ ] Each build is [signed](../operations/ci-and-release.md#signing), or an ADR accepts that it is not.
- [ ] Each build starts on its platform, shows the version of the tag, and loads a save of the previous release.
- [ ] Emoji, CJK, Thai and similar text is visible in the build, not only in the editor.
- [ ] The credits show the Godot license and the notices of the assets.

## Store

- [ ] Store text, icons, screenshots, accessibility tags and [age ratings](../../game-design/disciplines/ratings-and-compliance.md) match this version.
- [ ] The release notes agree with the changelog. They name what a player must know: changed saves, changed defaults, platforms that ended.
- [ ] It is written down how to stop the rollout and publish the previous version again. The previous version refuses a newer save without damaging it.

## Proof

- [ ] `sha256sum --check SHA256SUMS` passes on the downloaded files.
- [ ] `git tag --points-at <release-commit>` prints one version tag, and each archive name contains the same version.
- [ ] `git check-ignore .godot/export_credentials.cfg` prints the path, and `git ls-files | grep -iE 'keystore|\.jks|\.p12'` prints nothing.
