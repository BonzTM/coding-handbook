# UI And Theming

Layout with containers, one theme for the project, and screens that work without a mouse.

## Default Approach

A screen is a [self-contained scene](../foundations/scene-and-node-architecture.md) under the `GUI` node. It never reaches into `World`. To add one, follow [add-a-ui-screen.md](../recipes/add-a-ui-screen.md).

### Layout

- Give the root of a screen the **Full Rect** anchors. [Anchors](https://docs.godotengine.org/en/stable/tutorials/ui/size_and_anchors.html) also place a free element, such as a HUD corner. Everything else is in [containers](https://docs.godotengine.org/en/stable/tutorials/ui/gui_containers.html).
- Never set `position` or `size` on the child of a container. The container overwrites it at the next resize.
- State the size with size flags and stretch ratios, not with pixels.
- Nest containers. Do not compute a layout in `_ready()` or `_process()`.
- Use the container that names the purpose: `MarginContainer` for padding, `PanelContainer` for a background, `ScrollContainer` for overflow, `HBoxContainer` and `VBoxContainer` for stacks, `GridContainer` for grids.

### Theme

- One `Theme` resource styles the project. Save it as `.tres`, and register it under GUI > Theme > Custom.
- Godot looks for a value first in the overrides of the control, then in the themes of the control and its ancestors, then in the project theme. Each extra level can [hide a change](https://docs.godotengine.org/en/stable/tutorials/ui/gui_skinning.html) to the project theme.
- Give part of the interface its own theme only when it really looks different, for example a terminal inside the game. More than two of these need an ADR.
- A look that appears twice is a [type variation](https://docs.godotengine.org/en/stable/tutorials/ui/gui_theme_type_variations.html), such as `DangerButton`. A local override is for exactly one control. When a second control needs it, turn it into a variation in the same change.
- Change a style from code only for a state during play, such as a flash after damage. Everything static is in the theme.
- A control that draws itself reads its colors from the theme.

### Focus

- Call `grab_focus()` on the default control when a screen opens. [Without it](https://docs.godotengine.org/en/stable/tutorials/ui/gui_navigation.html), a gamepad cannot use the screen.
- Set the focus neighbors for each layout that is not one simple row or column, plus next and previous for Tab. For missing neighbors the engine guesses, which "may result in unintended behavior".
- `gui/common/auto_focus_strategy` decides that guess. New projects use `Balloon`. A project from before Godot 4.8 keeps the old strategy until you change the setting. Test the navigation after the change.
- Decorative controls have focus mode None. A control that must not take keyboard focus has Click.
- [input-handling.md](../foundations/input-handling.md) owns the `ui_*` actions. [accessibility.md](accessibility.md) owns text size, names for screen readers and reduced motion. [localization.md](localization.md) owns the text.

## Verification And Proof

- Show each screen at the smallest and the largest supported size, and at another aspect ratio. Nothing overlaps or is clipped.
- Use each screen with a gamepad only. The focus is visible, every control is reachable, and the order matches the layout.
- `grep -rn --exclude-dir=addons 'theme_override' --include='*.tscn' .` prints only single exceptions.
- Change the `Button` color in the project theme. Every screen follows. Then undo it.
- A test instantiates each screen, and it reaches `_ready()` without an error.
