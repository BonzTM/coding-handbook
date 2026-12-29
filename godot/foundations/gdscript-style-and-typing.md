# GDScript Style And Typing

The [official style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html) is the standard, and every declaration has a type. A deviation needs an ADR, because consistency is worth more than a preference.

## Default Approach

### Style

`gdformat` owns the layout. Do not argue with its output. [linting-and-formatting.md](../quality/linting-and-formatting.md) owns the tools. Lines stay under 100 characters, better under 80. Indent with tabs.

| Element | Form | Example |
|---|---|---|
| file | `snake_case.gd` | `health_component.gd` |
| class | PascalCase | `HealthComponent` |
| function, variable | snake_case | `take_damage` |
| private or virtual member | leading underscore | `_recalculate_path()` |
| constant | CONSTANT_CASE | `MAX_SPEED` |
| enum, member | PascalCase, CONSTANT_CASE | `Element.FIRE` |
| signal | past tense, snake_case | `door_opened` |

A PascalCase `.gd` file name breaks [exported builds](project-setup.md#names). [signals-and-decoupling.md](signals-and-decoupling.md) owns what a signal means.

### Member Order

`gdlint` checks this order with [`class-definitions-order`](https://github.com/Scony/godot-gdscript-toolkit/wiki/3.-Linter). Do not group members by feature. A reader finds a member by its kind.

1. `@tool`, `@icon`, then `class_name`, `extends` and the doc comment
2. signals, enums, constants
3. `@export` variables, public variables, private variables, `@onready` variables
4. `_init()`, `_ready()` and the other built-in callbacks
5. public methods, private methods, inner classes

### Types

Typed code runs on [optimized opcodes](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/static_typing.html), and completion and refactoring depend on the types.

- Write the type explicitly on each `@export` variable, member variable, signal parameter, function parameter and return value, including `-> void`.
- Use `:=` only for a local variable, and only when the right side shows the type: a literal, a constructor or a typed call. If the right side returns a `Variant`, write the type.
- `as` "silently casts the variable to `null` in case of a type mismatch at runtime". Check the result before you use it. Never chain a call to a bare `as`.
- Convert a value from an untyped source, such as `get_node()` or JSON, once at the boundary. Do not pass a `Variant` through layers.

### Warnings

The [warning system](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/warning_system.html) can turn each warning into an error.

- `debug/gdscript/warnings/untyped_declaration` is **Error**. An untyped declaration then does not compile.
- `debug/gdscript/warnings/unsafe_property_access` is **Error**. A wrong property or signal name on a typed node then does not compile ([0005](../decisions/0005-unsafe-property-access-is-an-error.md)). `unsafe_method_access` keeps its default, because it also rejects each call on a `Variant`. A wrong method name on a typed node therefore fails only when the line runs, so a test must run it.
- `inferred_declaration` keeps its default, because this handbook allows `:=` for obvious locals.
- Do not suppress a typing warning with `@warning_ignore`. A declaration that "cannot" have a type usually shows a `Variant` that crossed a boundary. Fix the boundary. An unavoidable suppression has a comment with the reason.
- Never lower a warning level for the whole project without an ADR.

## Verification And Proof

- `./verify.sh format lint import scripts` passes. The `scripts` stage loads every first-party script, so an untyped declaration fails even in a file that no test uses.
- For one file, run `gdlint <file>`. Do not use `godot --check-only`. It reports `Identifier not found` for a valid script that uses an autoload.
- A change to `debug/gdscript/warnings/*` in a pull request links an ADR.
