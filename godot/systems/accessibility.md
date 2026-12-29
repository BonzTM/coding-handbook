# Accessibility

How a Godot project implements the accessibility floor of the [game design handbook](../../game-design/disciplines/accessibility.md). That document owns what is required. This one owns how.

## Default Approach

Build the settings and the hooks before the first content. Each one is cheap at the start and expensive later.

| Requirement | Godot mechanism | Owner |
|---|---|---|
| full remapping | runtime `InputMap` changes, saved as JSON | [input-handling.md](../foundations/input-handling.md#rebinding-support) |
| text size | font sizes in the project theme, scaled at run time | [Text Size](#text-size) |
| signals without color | an icon, shape or label next to each color | [Signals Without Color](#signals-without-color) |
| subtitles | one subtitle scene that every speech player calls | [Subtitles](#subtitles) |
| screen readers | built-in support for `Control` nodes | [Screen Readers](#screen-readers) |
| less motion and flashing | one setting that each effect reads | [Motion And Flashing](#motion-and-flashing) |

Store the options with the other [user settings](save-and-load.md). Show them before the first challenge and in the pause menu.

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
- Put long text in a `ScrollContainer`. Wrap labels. Containers absorb the growth ([ui-and-theming.md](ui-and-theming.md)).

### Subtitles

- One scene shows subtitles. A speech player calls it with a speaker key, a text key and a duration. No other node shows speech text.
- Caption each sound that carries meaning, for example `[door opens behind you]`.
- Use a solid or dark translucent panel behind the text. Scale the text with the other text.
- Turn subtitles on by default for a first start.

### Signals Without Color

- Give each colored state a second channel in the same scene: an icon, a shape, a pattern or a label.
- Pair each sound cue with a visual cue.
- Do not offer a color filter as the solution.

### Screen Readers

Since Godot 4.5, the engine reports `Control` nodes to screen readers. The support is on by default (`accessibility/general/accessibility_support` in `docs.godotengine.org/en/stable/classes/class_projectsettings.html`).

- Set `accessibility_name` on each focusable control without text, such as an icon button. Use a translation key.
- Set `accessibility_live` on text that changes without focus, such as an objective or an error.
- Keep a complete focus order. A control that has no focus is not reachable.
- The support covers `Control` nodes. It does not describe a 2D or 3D world. If the design promises play without sight, plan audio cues as a feature.

### Motion And Flashing

> **Warning:** flashes can cause a seizure. The limit in the [game design handbook](../../game-design/disciplines/ratings-and-compliance.md#photosensitivity) applies with every setting. An option is not a substitute.

- Read one `reduce_motion` setting in each effect that shakes, flashes, zooms or uses hit stop.
- For its first value, use `DisplayServer.accessibility_should_reduce_animation() == 1`. The method returns -1 when the system does not say.

## Common Mistakes And Forbidden Patterns

- A text option that scales only the menu.
- An icon button that a screen reader announces as "button".
- Text in a texture.
- Subtitles that only some scenes show, because each scene has its own label.
- An effect with no link to `reduce_motion`.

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
