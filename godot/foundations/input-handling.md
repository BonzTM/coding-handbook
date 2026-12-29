# Input Handling

Game code sees named actions, never keys, buttons or axes. Then one script works with every device, and a player can change the bindings.

## Default Approach

### Actions

- Define each input as an action in the [InputMap](https://docs.godotengine.org/en/stable/tutorials/inputs/inputevent.html). Scripts use only its name.
- Name it as a snake_case verb phrase: `jump`, `move_left`, `open_inventory`.
- Give each action a keyboard or mouse binding and a gamepad binding when you create it. If the design excludes a device, say so in the pull request.
- `keycode`, `physical_keycode` and `button_index` appear only in the rebinding screen and in debug tools.
- The `ui_*` actions belong to the interface. Do not use them in gameplay. Otherwise a rebound jump key breaks the menus.
- The actions in `project.godot` are a contract. To add, rename or remove one, follow [add-an-input-action.md](../recipes/add-an-input-action.md).

### Event Order

An event passes these stages. A consumer stops it with `set_input_as_handled()`, or with `accept_event()` in a `Control`. Outside the `Control` tree, the deepest node gets it first.

| Stage | Use it for |
|---|---|
| 1. `_input()` | global capture before the interface: the pause key, a screenshot key, the rebinding screen. Almost nothing else, because it takes events away from focused controls |
| 2. `_gui_input()` | behavior inside one `Control` |
| 3. `_shortcut_input()` | keyboard shortcuts of a tool |
| 4. `_unhandled_key_input()` | keys that nothing took |
| 5. `_unhandled_input()` | gameplay events. What a menu or a text field took does not arrive here |
| 6. physics picking | clicks on 2D and 3D objects |

One node acts on an event, and it marks the event as handled at once. If two systems need the same event, the deeper one takes it and emits a [signal](signals-and-decoupling.md).

### Poll Or Event

Choose one for each action.

| Input | Read it with |
|---|---|
| continuous: movement, aim, held modifier | `Input` in `_physics_process()`, once in each [physics tick](../systems/physics-and-movement.md) |
| single: jump, interact, confirm | `event.is_action_pressed()` in `_unhandled_input()`. It fires once for each press at any frame rate. Polling in `_process()` can miss a press or count it twice |

```gdscript
func _physics_process(_delta: float) -> void:
	velocity.x = Input.get_axis("move_left", "move_right") * SPEED
	move_and_slide()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("jump"):
		_try_jump()
		get_viewport().set_input_as_handled()
```

Read the input at one node, and pass the intent down. Then the other scenes work in a test without a device.

### Rebinding

Every gameplay action can be rebound, on keyboard, mouse and gamepad. This is part of the [accessibility floor](../systems/accessibility.md).

1. Capture the new event in `_input()` of the settings screen. Mark it as handled, so that it does not reach the game.
2. If another action uses the binding, reject it or ask for confirmation.
3. Show the current bindings with `action_get_events()`. Change the [`InputMap`](https://docs.godotengine.org/en/stable/classes/class_inputmap.html) with `action_erase_events()` and `action_add_event()`.
4. Store the bindings in the [settings file](../systems/save-and-load.md), because `InputMap` changes exist only in memory. Store the action, the event type and a number: `{"jump": [{"type": "key", "physical_keycode": 32}]}`. Never store an `InputEvent` object. Build the event from these fields at start.
5. Reset with `InputMap.load_from_project_settings()`.

Do not offer the `ui_*` actions on the same screen. A broken `ui_accept` locks the player out of the menu that repairs it.

## Verification And Proof

- `grep -rnE --exclude-dir=addons --include='*.gd' 'keycode|button_index' .` prints only the rebinding screen and debug tools.
- A test asserts `InputMap.has_action()` for each action that the code uses. No action in `project.godot` is unused.
- A test sends an `InputEventAction` and checks the effect in the game.
- Open the pause menu. Confirm that gameplay input does nothing, without a `set_input_as_handled()` that was added only for this.
- Rebind an action and restart. The binding is still there. Reset, and the binding from `project.godot` returns.
