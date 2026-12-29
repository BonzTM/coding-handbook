<!--
Destination: docs/project-settings.md
Set each value in the editor. Commit the change of project.godot together with this file.
Replace every <PLACEHOLDER>. "Engine default, on purpose" is a valid entry. A missing row means
that nobody decided. Everything that is not listed keeps the engine default.
Setting names: docs.godotengine.org/en/stable/classes/class_projectsettings.html
-->

# Project Settings

The settings of <PROJECT_NAME> that differ from the engine default or were chosen on purpose. Compare each change of `project.godot` with this file.

## Application

| Setting | Value | Reason |
|---|---|---|
| `application/config/name` | `<PROJECT_NAME>` | It also names the `user://` directory. A later change leaves the saves of players behind. |
| `application/run/main_scene` | `res://<PATH_TO_MAIN>.tscn` | Without it, the project does not run in CI. |
| `application/config/version` | `<0.1.0>` | The only home of the version. When it is empty, an export has the version `1.0.0`. The release script compares it with the tag. |
| `debug/settings/gdscript/always_track_call_stacks` | `true` | Otherwise a release build [logs a script error without a call stack](<HANDBOOK_URL>/operations/observability.md). |

## Display And Rendering

The quotations are from [multiple resolutions](https://docs.godotengine.org/en/stable/tutorials/rendering/multiple_resolutions.html) and the class reference.

| Setting | Value | Reason |
|---|---|---|
| `rendering/renderer/rendering_method` | `<forward_plus / mobile / gl_compatibility>` | Decide first, because each material and light depends on it. Forward+ is the "high-end renderer designed for desktop devices". Mobile has "lower base overhead". Compatibility is for old and weak hardware and the web. |
| `rendering/rendering_device/driver.windows` | `d3d12` | Default of the Project Manager since Godot 4.6. Without the key, a project gets Vulkan. |
| `display/window/size/viewport_width` x `viewport_height` | `<1920x1080>` | The size that you design for: 1920x1080 on desktop, 1280x720 on mobile in landscape, 720x1280 in portrait, 640x360 for pixel art. The engine default 1152x648 means that nobody decided. |
| `display/window/stretch/mode` | `<canvas_items / viewport / disabled>` | `canvas_items` for most games, `viewport` for pixel art, `disabled` for an application that is not a game. |
| `display/window/stretch/aspect` | `<expand / keep / keep_width / keep_height>` | `keep` adds bars. `expand` fills the screen. `keep_height` is "usually the best option for 2D games that scroll horizontally". `keep_width` is for interfaces. Write down which part of the world a player with a wide screen can see. |
| `display/window/stretch/scale_mode` | `<fractional / integer>` | `integer` together with `viewport` for sharp pixel art. Otherwise `fractional`. |
| `gui/common/auto_focus_strategy` | `1` (Balloon) | Default of the Project Manager since Godot 4.8. It applies only where a control has no focus neighbor. |

## Input Actions

[Rules](<HANDBOOK_URL>/foundations/input-handling.md). To add an action, follow the [recipe](<HANDBOOK_URL>/recipes/add-an-input-action.md). A reset of the bindings restores what `project.godot` has.

| Setting | Value | Reason |
|---|---|---|
| `input_devices/joypads/ignore_joypad_on_unfocused_application` | `true` | The game does not react to a gamepad while another window is active. |

The engine already changes to full screen with `Alt+Enter`, as `ui_toggle_fullscreen`. Do not write a second switch.

| Action | Keyboard or mouse | Gamepad | Notes |
|---|---|---|---|
| `<move_left>` | `<A / Left>` | `<left stick -X>` | <pair with move_right> |
| `<jump>` | `<Space>` | `<bottom face button>` | |
| `pause` | Escape | Start | `PauseService` reads it |
| `<ACTION>` | `<BINDING>` | `<BINDING, or "none" with the reason>` | |

## Physics

| Setting | Value | Reason |
|---|---|---|
| `physics/3d/physics_engine` | `Jolt Physics` | Default of the Project Manager since Godot 4.6. Without the key, a project gets GodotPhysics3D. Only for 3D. |
| `physics/common/physics_ticks_per_second` | `60` | The engine default. The CPU cost grows with the rate. Below about 30, "physics behavior can break down". A higher rate helps very fast objects. Another value needs an ADR. |

| Layer | Name | Members | Looks for |
|---|---|---|---|
| `<1>` | `<world>` | `<walls, floors>` | `<nothing>` |

## GDScript Warnings

A change needs an ADR.

| Setting | Value | Reason |
|---|---|---|
| `debug/gdscript/warnings/untyped_declaration` | Error | The engine default is Ignore. As an error, an untyped declaration does not compile. |
| `debug/gdscript/warnings/unsafe_property_access` | Error | The engine default is Ignore. As an error, a wrong property or signal name on a typed node does not compile. |
| `debug/gdscript/warnings/inferred_declaration` | Ignore | `:=` is allowed for [obvious local variables](<HANDBOOK_URL>/foundations/gdscript-style-and-typing.md#types). |

## Translation

| Setting | Value | Reason |
|---|---|---|
| `internationalization/locale/fallback` | `<en>` | The language that is always complete. It appears when a translation is missing. |
| Localization > Translations | `<res://... .translation>` | An imported file that is not in this list has no effect, and `tr()` returns the key. |

`internationalization/pseudolocalization/*` is off in each commit.

## Proof

- `./verify.sh` passes in a clean clone.
- A test asserts `InputMap.has_action()` for each action in the table.
- Each changed setting in `project.godot` has a row here.
