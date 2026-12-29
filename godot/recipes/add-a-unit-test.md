# Recipe: Add A Unit Test

[testing.md](../quality/testing.md) has the rules and the choice of the framework.

## Files To Touch

- `test/unit/<source path>/test_<subject>.gd`
- the script under test, only when its logic must first move out of `_process()` or `_input()`

## Steps

1. Extend `GutTest`, or `GdUnitTestSuite` in a gdUnit4 project. File and function names start with `test_`.
2. Test decisions as plain function calls. They need no tree.
3. For a node, create it and let the framework free it: `add_child_autofree(scene.instantiate())` in GUT, `auto_free(...)` in gdUnit4. Pass fakes in the way the owner passes real objects. Do not replace an autoload.
4. For frames or timing, use the awaiters of [GUT](https://gut.readthedocs.io/), or the [scene runner](https://godot-gdunit-labs.github.io/gdUnit4/latest/advanced_testing/sceneRunner/) of gdUnit4: `scene_runner("res://characters/goblin/goblin.tscn")` with `simulate_frames(n)`. The runner frees itself.
5. Check return values, state and signals. Do not check private fields or inner nodes.
6. Run `./verify.sh test`. For one file, use `-gtest=res://<path>` in the [GUT command](../quality/testing.md#headless-runs) in place of `-gdir` and `-ginclude_subdirs`. With `-gdir`, GUT still runs every test.
7. Repair each reported orphan node. It is a leak in the game too.

## Invariants

- A test runs without a display, an editor or a manual step.
- A test checks one behavior. Its failure message says what broke.

## Proof

- The test fails before the change and passes after it.
- `./verify.sh` passes.
