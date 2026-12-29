# New Project Checklist

From an empty directory to a game that builds, tests and starts. The project is a copy of [examplegame](../reference/examplegame/README.md).

## Create The Repository

```bash
export GODOT=<path to the pinned Godot editor>
<handbook checkout>/godot/templates/new_project.sh <my_game> <new directory>
cd <new directory>
python3 -m venv .venv
.venv/bin/pip install --require-hashes -r requirements-dev.txt
PATH="$PWD/.venv/bin:$PATH" ./verify.sh
```

The name uses lowercase letters, digits and underscores. `tools/pins.env` names the engine version. On Linux x86_64, `tools/install_godot.sh <directory>` installs it with the export templates. On other systems, install both from the [archive](https://godotengine.org/download/archive/).

- [ ] The last command prints `verify: passed`. Then `git add --all && git commit` before you change it. The first import updates files of the addon.
- [ ] Each `<PLACEHOLDER>` in `README.md`, `AGENTS.md`, `docs/project-settings.md` and `decisions/0001-project-baseline.md` is filled, or its row is deleted.

## Decide

- [ ] The [concept intake](../../game-design/checklists/concept-intake.md) is complete, and the design documents are in `design/`.
- [ ] Questions that are not about design have a default from [spec-intake.md](../../platform/process/spec-intake.md). The `README.md` lists the assumptions, non-goals and acceptance criteria.
- [ ] ADR `0001` records the [baseline](../decisions/README.md#when-a-game-needs-a-record).
- [ ] C# is ruled out or [justified](../foundations/gdscript-vs-csharp.md). It excludes the web.
- [ ] Each value in `docs/project-settings.md` equals `project.godot`, also the renderer and the base window size.
- [ ] The `LICENSE` was chosen on purpose.

## Replace The Example

- [ ] The [first real scene](../recipes/add-a-scene.md) is in place. The goblin and harvest files, their tests, fixtures and workbook row are deleted.
- [ ] `main.gd` still prints `<name> <version> ready` at start. The gate reads this line.
- [ ] `game_state.gd`, `player_settings.gd` and `tools/write_save_fixture.gd` have your fields. In a game that never shipped, set `VERSION` to 1, and delete the example migration with its fixture.
- [ ] The workbook has at least one row. If the game has no enemies, change the class and the paths in `tools/generate_balance.gd`. Without a workbook, delete that file, `design/balance/` and `balance` from `STAGES` in `verify.sh`.
- [ ] `localization/text.csv` has your keys and languages, and `project.godot` lists each generated `.translation` file.
- [ ] The [accessibility settings](../systems/accessibility.md) are in place before content.

## Export And CI

- [ ] There is one [export preset](../recipes/set-up-ci-export.md) for each shipped platform.
- [ ] No key, password or certificate is in the repository.
- [ ] CI is green on the first pull request, and the build is uploaded. The [branch rule](../../platform/process/git-workflow.md#merge) requires the `verify` check.

## Proof

- [ ] `./verify.sh` passes from a second, clean clone.
- [ ] `git lfs ls-files` lists each binary asset outside `addons/gut`.
- [ ] `git ls-files | grep -E '\.(scn|res|translation)$'` prints nothing.
