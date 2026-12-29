# Recipe: Add An Autoload

Only for a system with a wide scope that owns its own data. If you only need events between unrelated scenes, use an [event bus](../foundations/signals-and-decoupling.md#event-bus).

## Files To Touch

- `autoload/<system_name>.gd`
- the `[autoload]` section of `project.godot`
- the scenes that use it, an ADR, and tests

## Steps

1. Write down why a node in the scene, a `static` function and a shared `Resource` [do not work](../foundations/scene-and-node-architecture.md#autoloads). Put the reason into the ADR. For an autoload that keeps no state between scenes, the pull request is enough. Without a reason, stop.
2. Write the script: typed public methods for its data, past-tense signals for its changes.
3. Register it in Project Settings > Autoload with a PascalCase name.
4. Let scenes call its methods and connect to its signals. It never reaches into a scene and keeps no reference to a node that it does not own.
5. Test the public methods, where possible without a scene.

## Invariants

- It owns no data of another object, and it collects no unrelated state.
- Nobody frees it, because the engine crashes, and nobody creates a second instance. Clean up in `_exit_tree()` or in a `reset()` that the game calls.
- State that must survive the exit goes to the [save service](../systems/save-and-load.md).
- An event bus that gets state or logic becomes a system, and starts again at step 1.

## Proof

- `git diff project.godot` shows one new line in `[autoload]` and nothing else.
- A search finds no `free()` or `queue_free()` on it, and no `new()` of its script.
- `./verify.sh` passes.
