# Recipe: Add An Input Action

[input-handling.md](../foundations/input-handling.md) has the rules.

## Files To Touch

- the `[input]` section of `project.godot`, and the table in `docs/project-settings.md`
- the script that reads the action
- the list of the rebinding screen
- tests

## Steps

1. Choose a `snake_case` verb phrase. Check `[input]` for the same name or binding. Do not reuse a `ui_*` action.
2. Add it under Project Settings > Input Map, with a keyboard or mouse binding and a gamepad binding. If you leave one out, give the reason in the pull request.
3. Read it in one way. For a single event, use `event.is_action_pressed()` in `_unhandled_input()`, then `set_input_as_handled()`. For a continuous value, use `Input` in `_physics_process()`.
4. Read it at the node that owns the behavior, and pass the intent down.
5. Add it to the rebinding list. Check that its binding is saved and applied at start. The binding in `project.godot` is what a reset restores, so it must not be empty or in conflict.
6. Test that `InputMap.has_action()` is true, and that an `InputEventAction` causes the effect.

## Invariants

- No `keycode` or `button_index` in gameplay.
- The rebinding screen for gameplay does not offer `ui_*` actions.

## Proof

- Both bindings work on a real device. With the pause menu open, the action does nothing.
- Rebind it and restart. The new binding is there. Reset, and the default returns.
- `./verify.sh` passes.
