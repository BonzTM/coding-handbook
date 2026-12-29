# Recipe: Add A Scene

For a character, a prop, a part of a level or another unit of gameplay. For a screen, use [add-a-ui-screen.md](add-a-ui-screen.md). [scene-and-node-architecture.md](../foundations/scene-and-node-architecture.md) has the rules.

## Files To Touch

- a new directory next to related scenes, such as `characters/goblin/`, with `goblin.tscn`, `goblin.gd` and the assets that only this scene uses
- the scene or script that creates it
- a [test](add-a-unit-test.md)

## Steps

1. Create the scene. The root has a PascalCase name and the type that fits: `CharacterBody2D`, `Node2D`, `Control`.
2. Attach the script to the root. Add a `class_name` only if other code uses the type.
3. Declare what the scene needs as exported properties or a `setup()` method, and what it reports as [signals](add-a-signal-contract.md).
4. In the owner: `preload` the scene, call `instantiate()`, pass in the dependencies, connect the signals in code, then call `add_child()`.
5. Run `./verify.sh import`. The first run creates the `.uid` file and fails, because Git does not have it. Add the file and run it again.

## Invariants

- No `get_parent()`, no `/root/...` path and no autoload in the logic of the scene.
- Names are `snake_case`.

## Proof

- The scene runs alone (F6) without an error.
- A test creates it with fakes and checks its signals.
- A test or a run of the owner shows that the scene appears and that its signals arrive.
- `./verify.sh` passes.
