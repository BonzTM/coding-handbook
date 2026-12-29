# 0005. Unsafe property access is an error

## Status

Accepted, 2026-12-29.

## Context

The signals page said that a wrong signal name on a typed node fails when the script compiles. That was false with the settings of this handbook. `goblin.dieed.connect(...)` compiled, the `scripts` stage passed, and the error came when the line ran.

## Decision

`debug/gdscript/warnings/unsafe_property_access` is an error in every project.

## Consequences

- A wrong property or signal name on a typed node does not compile. [probe_gate.sh](../reference/probe_gate.sh) proves it.
- Code that reads a property of a subtype through a variable of the base type needs a cast or a typed variable.

## Alternatives Considered

- **Only a warning in the text.** Rejected. An agent takes a green `scripts` stage as proof.
- **`unsafe_method_access` as an error too.** Rejected. It also rejects each method call on a `Variant`, for example on a value from a parsed Dictionary, and the reference would need casts that prove nothing.
