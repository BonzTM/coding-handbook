# PR Review Checklist

For the reviewer of a Godot change. The general rules are in [git-workflow.md](../../platform/process/git-workflow.md#review).

## Files

- [ ] The diff of each scene has only nodes that the change needed. An unrelated re-save hides the real change.
- [ ] Scenes and resources are text. There is no `.scn`, `.res`, `.godot/` or `*.translation`.
- [ ] A moved or renamed script or asset took its `.uid` or `.import` file with it, and its name is still `snake_case`.
- [ ] A new addon has a source, a version and an ADR.

## Contracts

- [ ] A changed signal, action, save field, translation key or RPC changed in [every place that uses it](../maintainer-reference.md#contracts), in this pull request.
- [ ] No scene uses the inner node paths of another scene.
- [ ] A tuning number changed in the workbook, its CSV and the generated `.tres` file together.
- [ ] No type warning is suppressed, and each new `gdlint:ignore` has a reason.

## Export And Settings

- [ ] `export_presets.cfg` changed only if this is an export change. It has no key or password.
- [ ] Each change in `project.godot` is intended and has a row in `docs/project-settings.md`.

## Proof

- [ ] `./verify.sh` is green in CI.
- [ ] A test proves the changed behavior, and a new scene runs alone in a test.
- [ ] A performance change has a [capture](../operations/performance-and-profiling.md) from before and from after.
- [ ] The description follows the [template](../templates/pull_request_template.md), with the table of scenes and scripts.
