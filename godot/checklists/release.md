# Release Checklist

Release-cut checklist for a Godot 4.x project: run it on the release commit before pushing the tag, and again before any artifact reaches players or a storefront. The owning doc for every fix is [../operations/ci-and-release.md](../operations/ci-and-release.md).

## Version And Tag

- [ ] Is the player-facing version string bumped in its committed home (`application/config/version` in `project.godot` or the repo's equivalent), so the running build can report exactly what it is?
- [ ] Is the changelog updated for this version with player- and operator-facing changes, including any save-schema bump and its migration behavior?
- [ ] Is the release tag `v<MAJOR>.<MINOR>.<PATCH>` placed on the exact commit CI proved, per [../operations/ci-and-release.md](../operations/ci-and-release.md) (## Versioning And Release Artifacts)?
- [ ] Do the tag, changelog heading, in-game version string, and artifact names all embed the same version?

## Source And CI Gate

- [ ] Is `./verify.sh` green in CI on the release commit?
- [ ] Was every shipped artifact produced by a CI `godot --headless --export-release` job triggered by the tag — none hand-clicked from a dev machine's editor, so the shipped build cannot drift from what CI proves?
- [ ] Is no keystore or credential file tracked?

## Artifact Smoke Test

- [ ] Does each exported binary launch on its target platform — not merely export green — and show the expected version string?
- [ ] Are all shipped artifacts `--export-release` builds, with `--export-debug` reserved for internal QA and crash triage?
- [ ] Does the draft release hold an archive for each platform, `sbom.cdx.json`, `SHA256SUMS` and, where available, the attestations?
- [ ] Is each platform build signed as [Signing](../operations/ci-and-release.md#signing) requires, or does an ADR accept the unsigned build?
- [ ] Does the credits screen show the Godot license and the asset notices?
- [ ] If the game ships text needing ICU data (emoji, CJK, Thai, and similar scripts), does the exported build render it — not just the editor ([../systems/localization.md](../systems/localization.md))?

## Save Compatibility

- [ ] Does a save file written by the previous shipped version load through the migration ladder to a validated current-version state in this build ([../systems/save-and-load.md](../systems/save-and-load.md))?
- [ ] If the save schema changed, is the envelope `version` bumped with its stepwise migration, is a fixture for the prior version committed under `test/`, and does a future-version file still refuse to load?

## Store And Platform Metadata

- [ ] Are store listings, icons, screenshots, accessibility tags and content ratings current for anything player-visible this release changed ([ratings-and-compliance.md](../../game-design/disciplines/ratings-and-compliance.md))?
- [ ] Is it recorded how to stop the rollout and publish the previous version again, and does the previous version refuse a newer save without damage?
- [ ] Are per-platform release requirements met — mobile signing material valid and the platform's monotonically increasing build identifier bumped in the export preset — with platform review lead time in the release plan?
- [ ] Are published release notes consistent with the changelog, mentioning anything an operator or player must act on (save migrations, changed defaults, dropped platforms)?

## Proof

- [ ] `sha256sum --check SHA256SUMS` passes on the downloaded files.
- [ ] Each uploaded artifact was launched on its target platform and the displayed version matches the tag.
- [ ] The committed previous-version fixture save loads in the release build with no migration or validation error.
- [ ] `git tag --points-at <release-commit>` prints exactly one `v`-prefixed tag, and every published artifact name embeds the same version.
- [ ] `git check-ignore .godot/export_credentials.cfg` succeeds and `git ls-files | grep -iE 'keystore|\.jks|\.p12'` returns nothing.
