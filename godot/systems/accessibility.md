# Accessibility

How to build what the [game design handbook](../../game-design/disciplines/accessibility.md) requires.

## Default Approach

Build these before the first content, because each one is expensive later. Store the options with the other [settings](save-and-load.md). Show them before the first challenge and in the pause menu.

| Requirement | In Godot |
|---|---|
| full remapping | [runtime `InputMap` changes](../foundations/input-handling.md#rebinding), saved as JSON |
| text size | font sizes of the project theme, scaled at run time |
| signals without color | an icon, shape, pattern or label next to each color, in the same scene. A color filter is not the solution |
| signals without sound | a visual cue for each sound cue |
| subtitles | one subtitle scene that every speech player calls |
| screen readers | built-in support for `Control` nodes |
| less motion and flashing | one setting that each effect reads |

### Text Size

Offer at least 100% to 200%. Scale the theme, not the window: `content_scale_factor` also enlarges the art and pushes controls off the screen.

```gdscript
class_name TextScale
extends RefCounted
## Scales every font size of the project theme. Pass an unchanged copy as [param base].


static func apply(theme: Theme, base: Theme, factor: float) -> void:
	theme.default_font_size = roundi(base.default_font_size * factor)
	for type: String in base.get_font_size_type_list():
		for item: String in base.get_font_size_list(type):
			theme.set_font_size(item, type, roundi(base.get_font_size(item, type) * factor))
```

- Get the live theme from `ThemeDB.get_project_theme()`. Set `default_font_size` in it.
- Controls take the new size on the next frame.
- A local font size override does not scale. Use a type variation instead.
- Put long text into a `ScrollContainer` and wrap labels. [Containers](ui-and-theming.md#layout) absorb the growth.
- Never put text into a texture.

### Subtitles

- One scene shows subtitles. A speech player calls it with a speaker key, a text key and a duration. No other node shows speech text.
- Caption each sound that carries meaning, for example `[door opens behind you]`.
- Put a solid or dark translucent panel behind the text. The text follows the text size setting.
- Turn subtitles on by default for a first start.

### Screen Readers

Since Godot 4.5, the engine reports `Control` nodes to screen readers. [`accessibility/general/accessibility_support`](https://docs.godotengine.org/en/stable/classes/class_projectsettings.html) is on by default.

- Set `accessibility_name`, a translation key, on each focusable control without text. Otherwise a reader says only "button".
- Set `accessibility_live` on text that changes without focus, such as an objective or an error.
- Keep a complete [focus order](ui-and-theming.md#focus). A control without focus is not reachable.
- The support does not describe a 2D or 3D world. If the design promises play without sight, plan audio cues as a feature.

### Motion And Flashing

> **Warning.** Flashes can cause a seizure. The [limit](../../game-design/disciplines/ratings-and-compliance.md#photosensitivity) applies with every setting. An option is not a substitute.

- Read one `reduce_motion` setting in each effect that shakes, flashes, zooms or uses hit stop.
- For its first value, use `DisplayServer.accessibility_should_reduce_animation() == 1`. The method returns -1 when the system does not say.

## Verification And Proof

- A scene test finds each focusable control that has neither text nor `accessibility_name`:

```gdscript
func assert_controls_have_names(root: Node) -> void:
	for node: Node in root.find_children("*", "Control", true, false):
		var control: Control = node
		if control.focus_mode == Control.FOCUS_NONE:
			continue
		var text: Variant = control.get("text")
		var named: bool = text is String and text != "" or control.accessibility_name != ""
		assert_true(named, "%s has no name for a screen reader" % control.get_path())
```

- A test applies the largest text size, waits one frame, and checks a label's `get_theme_font_size("font_size")`.
- A person plays one full session at the largest text size, one without sound, one with only remapped keys, and one with a grayscale screen effect.
- A person completes the main menu and the settings with a screen reader on one shipped platform.
