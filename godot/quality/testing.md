# Testing

Test the logic without the scene tree first, one scene alone second, and scenes together last. All tests run headless with one framework, locally and in CI with the same command.

## Default Approach

### Test Types

| Type | Use for | Directory |
|---|---|---|
| unit | `static` functions, `RefCounted` classes, `Resource` checks. No tree | `test/unit/` |
| scene | one scene alone: public methods, state, signals | `test/unit/` |
| integration | several scenes, physics, save and load, autoloads | `test/integration/` |
| failed write | a full disk. It runs with a file size limit of 1 KiB | `test/full_disk/` |

- Name a test file `test_<subject>.gd`, and mirror the source path: `test/unit/characters/player/test_player.gd` tests `characters/player/player.gd`. [GUT finds](https://gut.readthedocs.io/en/latest/Command-Line.html) files by the `test_` prefix.
- Test code has the same style and types as game code.
- To add one, follow [add-a-unit-test.md](../recipes/add-a-unit-test.md).

### Framework

| Project | Framework |
|---|---|
| GDScript only. The default | [GUT](https://github.com/bitwes/Gut). Each release supports one Godot minor, so [pins.env](../reference/examplegame/tools/pins.env) has both versions |
| with C# scripts, or when tests must run from Visual Studio or Rider | [gdUnit4](https://github.com/godot-gdunit-labs/gdUnit4), with [gdUnit4Net](https://github.com/godot-gdunit-labs/gdUnit4Net) for C# |

- Use one framework for each repository. Two need two runners for the same proof.
- Another choice needs an ADR, also gdUnit4 "just in case".
- Commit the framework under `addons/`. Exclude it and `test/` from each [export preset](../operations/ci-and-release.md#export-presets).

### Scenes And Signals

- Instantiate the scene alone, and give it fakes for what its parent would pass in. Free it with the helper of the framework, such as `add_child_autofree()`. A node that stays alive changes the next test.
- Check the public surface: methods, exported state and signals. Do not check node paths inside the scene, because the layout can change.
- Check that a signal fired, and with which arguments.
- Never wait for real time, as in `await get_tree().create_timer(0.5).timeout`. It is a race or lost time. Wait for the signal, or simulate frames.
- Code in `_physics_process()` runs on the physics tick. Simulate physics frames, in `test/integration/`.
- Send an `InputEventAction`, not a key.
- Pass a dependency in, instead of changing an autoload in the test. If the test needs the autoload, give it a `reset()`.
- Test save and load with real files, including damaged ones.

### Repeatable Scenarios

Use the [gameplay harness](gameplay-harness.md) when a regression needs a specific starting state and sequence of actions. Run rule checks in the existing suite. Capture visual evidence separately with rendering enabled.

### Headless Runs

`./verify.sh test full_disk` runs the tests of a project. To run GUT alone:

```bash
godot --headless -s addons/gut/gut_cmdln.gd -gdir=res://test/unit -ginclude_subdirs -gexit </dev/null
```

> **Warning.** Do not copy `-d` from the GUT documentation. A runtime error then stops in the debugger, and the run hangs, or exits 0 when stdin is closed.

- GUT exits 1 when a test fails. It exits 0 when it skips a file that does not parse, and when it finds no test. The gate checks for both.
- In a new clone, run `godot --headless --import` first, because Git does not have the import cache.
- With gdUnit4, replace the GUT call in `verify.sh` with `GODOT_BIN="$GODOT" ./addons/gdUnit4/runtest.sh --headless --ignoreHeadlessMode -a ./test`. Without that flag, gdUnit4 stops in headless mode. A test that simulates input to the interface needs a virtual display, such as `xvfb-run`, instead of `--headless`.

## Verification And Proof

- `./verify.sh` passes.
- The new test fails without the change.
- Each new script or scene has its `test_` file, and each contract signal has a check of its emission.
- The framework reports no orphan node.
