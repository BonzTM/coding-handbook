# New Project Checklist

Bootstrap a new Godot repository from [examplegame](../reference/examplegame/README.md).

## Create The Repository

```bash
export GODOT=<path to the pinned Godot editor>
<handbook checkout>/godot/templates/new_project.sh <my_game> <new directory>
cd <new directory>
python3 -m venv .venv
.venv/bin/pip install --require-hashes -r requirements-dev.txt
PATH="$PWD/.venv/bin:$PATH" ./verify.sh
```

The name uses lowercase letters, digits and underscores. `tools/pins.env` names the engine version. On Linux x86_64, `tools/install_godot.sh <directory>` installs it with the export templates. On other systems, install both from `godotengine.org/download/archive/`.

- [ ] Does the last command print `verify: passed` before you change any code?
- [ ] Is each `<PLACEHOLDER>` in `AGENTS.md` and `docs/project-settings.md` filled, or its row deleted?

## Decide

- [ ] Is the design intake complete ([concept-intake.md](../../game-design/checklists/concept-intake.md)), with the design documents in `design/`?
- [ ] Does ADR 0001 record the engine version, renderer, scripting language, platforms and test framework ([architecture-decision-records.md](../decisions/architecture-decision-records.md))?
- [ ] Is C# ruled out or justified ([gdscript-vs-csharp.md](../foundations/gdscript-vs-csharp.md))? It rules out web export.
- [ ] Does each value in `docs/project-settings.md` match `project.godot`, including the base window size and the renderer?
- [ ] Is a `LICENSE` chosen on purpose?

## Replace The Example

- [ ] Is the first real scene in place ([add-a-scene.md](../recipes/add-a-scene.md)), and are the goblin files, their test and their workbook row deleted?
- [ ] Does `main.gd` still print `<name> <version> ready` at start? The gate reads this line.
- [ ] Do `game_state.gd` and `player_settings.gd` hold your fields? In a game that never shipped, set `VERSION` to 1 and delete the example migration with its fixture.
- [ ] If the game has no balance workbook, are `tools/generate_balance.gd` and `design/balance/` deleted?
- [ ] Are the accessibility settings and hooks in place before content ([accessibility.md](../systems/accessibility.md))?

## Export And CI

- [ ] Is there one export preset for each shipping platform ([set-up-ci-export.md](../recipes/set-up-ci-export.md))?
- [ ] Is no key, password or certificate in the repository?
- [ ] Is CI green on the first pull request, with the build uploaded?

## Proof

- [ ] `./verify.sh` passes from a second, clean clone.
- [ ] `git lfs ls-files` lists each binary asset outside `addons/gut`.
- [ ] `git ls-files | grep -E '\.(scn|res|translation)$'` prints nothing.
