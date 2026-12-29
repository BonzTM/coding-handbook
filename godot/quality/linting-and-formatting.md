# Linting And Formatting

What checks GDScript source, how it is pinned and where it runs.

## Default Approach

**gdtoolkit** (`github.com/Scony/godot-gdscript-toolkit`) provides `gdformat` and `gdlint`. The style rules are in [gdscript-style-and-typing.md](../foundations/gdscript-style-and-typing.md). C# scripts follow [the C# linting policy](../../csharp/quality/linting.md).

- `gdlint` does not check types. The `untyped_declaration` setting does, and only when a script loads. `tools/check_scripts.gd` loads every script.
- [requirements-dev.in](../reference/examplegame/requirements-dev.in) is the home of the version. `requirements-dev.txt` locks it and its dependencies with hashes. An unlocked dependency broke an earlier release of this tool.
- [.gdlintrc](../reference/examplegame/.gdlintrc) is the shared configuration. Copy it.
- Line length is 100 in both tools. If they differ, formatted code fails lint.
- Check first-party scripts only. Vendored code in `addons/` keeps its own style.
- A different formatter, for example `github.com/GDQuest/GDScript-formatter`, is a decision for the whole repository. Record it in an ADR.

### Suppressions

Use the narrowest form: `# gdlint:ignore = rule-name` on the line, or a `disable` and `enable` pair around a block. Give the reason in the same comment. If several files need the same suppression, change `.gdlintrc` instead.

### Editor And Pre-Commit

`gdformat` rewrites files in place. Its documentation warns about data loss, so run it on staged or committed work.

The hook uses the installed version, so the repository has one version home:

```yaml
repos:
  - repo: local
    hooks:
      - id: gdformat
        name: gdformat
        entry: gdformat
        language: system
        files: '\.gd$'
        exclude: '^addons/'
        require_serial: true
      - id: gdlint
        name: gdlint
        entry: gdlint
        language: system
        files: '\.gd$'
        exclude: '^addons/'
        require_serial: true
```

## Common Mistakes And Forbidden Patterns

- `gdformat --check .` in a project with addons. It also checks the vendored code and fails.
- A clean `gdlint` run presented as proof of typed GDScript.
- A `disable` comment without the matching `enable`.
- An unpinned install, or a second version in the pre-commit file.

## Verification And Proof

- The `format`, `lint` and `scripts` stages of `./verify.sh` pass.
- `pre-commit run --all-files` passes, if the repository uses it.
