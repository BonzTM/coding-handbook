# Recipe: Add A UI Screen

For a menu, a HUD panel or a dialog. [ui-and-theming.md](../systems/ui-and-theming.md) has the rules.

## Files To Touch

- `ui/<screen_name>/` with the scene, the script and its assets
- the project theme, if the screen needs a new type variation
- the translation source, for each new key
- the scene that opens it, normally under `GUI`
- a [test](add-a-unit-test.md)

## Steps

1. Create a `Control` root with Full Rect anchors. Build the inside from containers.
2. Attach the typed script. The owner passes in what it needs.
3. Style it with the project theme. Turn a new look that repeats into a type variation.
4. Write each text as a [translation key](../systems/localization.md), and add the key to the source in the same change. Use `tr()` for text that code builds.
5. Set the focus modes, the neighbors, Next and Previous.
6. Call `grab_focus()` on the default control when the screen opens.
7. Report results as signals, such as `options_applied` or `screen_closed`. The owner decides what they mean. The screen does not free itself and does not change the scene.
8. In the owner, create the screen under `GUI`, connect the signals in code, and connect what opens and closes it.

## Invariants

- No `position` or `size` on the child of a container.
- The screen reaches nothing outside itself, and works without a mouse.

## Proof

- Run it alone (F6) at the smallest and the largest window size. Nothing overlaps or is clipped.
- Use it with a gamepad only. The focus is visible at once, and every control is reachable in the visual order, also with Tab.
- Turn on [pseudolocalization](../systems/localization.md#pseudolocalization). Each text changes, and longer text fits.
- `grep -n theme_override <screen_name>.tscn` prints only single exceptions.
- A test creates it, activates a control and checks the signal. The [name test](../systems/accessibility.md#verification-and-proof) passes.
- `./verify.sh` passes.
