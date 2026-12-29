# Maintainer Reference

Why the handbook has these rules, how a node lives, and what usually goes wrong. Read [AGENTS.md](AGENTS.md) first.

## The Main Choices

| Choice | Reason |
|---|---|
| one gate script | the gate was once a list of commands that nobody had run. It passed a build without textures ([0004](decisions/0004-one-gate-script-and-checksummed-engine.md)) |
| scenes without outside dependencies | a scene can be tested, reused and reviewed alone |
| few autoloads | global state is changed from everywhere, so nobody finds the source of a bug |
| typed GDScript as an error | a wrong type fails in the gate, not in front of a player. `gdlint` does not check types |
| JSON for everything that a user can write | resource and `ConfigFile` files can run code ([0001](decisions/0001-json-for-user-settings.md)) |
| the workbook owns numbers | a number with two homes had two values ([0003](decisions/0003-balance-workbook-generates-resources.md)) |
| one theme | a change to the look happens once |
| no object pools | GDScript has no garbage collector to relieve |

## Directory Map

| Area | Holds | Never |
|---|---|---|
| `Main` scene | entry point, the split into `World` and `GUI`, the exchange of levels | gameplay rules, state of single entities |
| `autoload/` | systems that own their data: transitions, saves, music, event bus | state of one scene |
| `characters/`, `levels/` | scenes with their scripts and assets | access outside their own tree |
| `ui/` | screens and the theme | game logic, except showing it and passing input on |
| `data/` | `Resource` scripts and generated `.tres` files | saves, or data that a user can write |
| `persistence/` | save and settings schemas, the verified write | scene logic |
| `addons/` | third-party code, unchanged | patches without an ADR |
| `test/` | tests and fakes | game code |

## Life Of A Node

1. `_init()` runs before the node is in the tree.
2. `_enter_tree()` runs [from parent to child](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_notifications.html).
3. `_ready()` runs once, from child to parent. Connect signals here.
4. `_process()` runs for each drawn frame, and `_physics_process()` on the [physics tick](systems/physics-and-movement.md).
5. Input arrives in the order of [Event Order](foundations/input-handling.md#event-order).
6. `_exit_tree()` runs when the node leaves the tree. `NOTIFICATION_PREDELETE` comes before the engine deletes the object.

## Tests

[testing.md](quality/testing.md) owns the types and the framework. Choose the boundary, not the number of tests: a unit test of the stats does not prove that the HUD reacts to `health_changed`.

For repeated comparisons, use the [gameplay harness](quality/gameplay-harness.md) within these test categories. Keep rendered comparisons separate so a headless rule test never depends on an image.

## Contracts

A change to one of these reaches code that you do not see in the diff.

| Contract | A change breaks |
|---|---|
| signal name and parameters | each connection |
| InputMap action name | scripts, and the stored bindings of players |
| save schema | the saves of all players |
| translation key | each language file |
| `@rpc` signature | every client that is not updated |
| directory in the `export_path` of a preset | the name of the release archive |

## Engine Versions

Stay at most one minor behind the stable release. A minor release does ["not break compatibility in a major way for the vast majority of projects"](https://docs.godotengine.org/en/stable/about/release_policy.html), with exceptions, so it gets its own pull request.

## Typical Failures

| Symptom | Cause | Fix |
|---|---|---|
| the exported game does not find a file that the editor finds | wrong case in the path | rename to `snake_case`, export again |
| a data file is missing only in the export | a `.csv` that Godot imported as a translation | generate a `.tres` file |
| textures are missing only in CI | checkout without `lfs: true` | add it |
| CI is green and the game is broken | a bare Godot command as the gate | `./verify.sh` |
| crash at a transition or at the exit | `free()` or `queue_free()` on an autoload | remove it |
| a scene breaks in a new place | a path to `/root` or a sibling | the parent passes the node in |
| movement jitters or depends on the frame rate | movement in `_process()`, or no `delta` | `_physics_process()` with `delta` |
| the interface takes gameplay input, or the reverse | gameplay listens in `_input()` | `_unhandled_input()`, and mark events as handled |
| a shared save or mod runs code | `ResourceLoader.load()` or `ConfigFile.load()` | JSON with validation |
| large diffs that nobody can merge | `.godot/` in Git, or assets outside LFS | [project-setup.md](foundations/project-setup.md#version-control) |
