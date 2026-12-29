# Style And Review

What Ruff cannot decide: names, docstrings, comments and function shape.

## Default Approach

Ruff owns format and mechanical style. See [linting](../quality/linting.md).

### Names

- An exception ends in `Error`. A boolean reads as a statement: `is_ready`, `has_access`, `should_retry`.
- `UPPER_SNAKE_CASE` is for a module constant that never changes.
- `utils`, `helpers`, `common`, `manager`, `processor` and `data` hide the owner. Name what the module owns.
- One leading underscore marks an internal name. Do not use two for privacy.

### Docstrings

Every public module, class, function and `Protocol` member has a docstring in Google style. It says what the signature cannot: conditions, side effects, errors, cancellation, ownership, thread safety and compatibility. Do not repeat the name or the types. Private code needs one only when its contract is not obvious.

### Comments

A comment gives a reason: a constraint, a rejected simpler way, a security assumption or a suppression. Delete one that describes the code. A TODO names an owner or issue and the condition for its removal. A workaround links the upstream defect.

### Public Surface

Keep `__init__.py` empty, unless it is a deliberate facade. A facade imports explicit names and lists them in `__all__`. Each of them is a compatibility promise. Never use a wildcard import. Import absolutely between packages.

### Functions And Modules

- A function does one thing. Return early instead of nesting.
- Aim for 30 logical lines. More than 60 needs a written reason.
- Separate I/O from parsing and decisions, so that the decision has a test without I/O.
- Use keyword-only parameters for several values of one type, and for optional values.
- Replace a boolean that switches behavior with two functions or an enum.
- Review a module at 300 to 500 lines. Split it by responsibility, not by size.
- No mutable global, and no I/O or registration on import.

### Review Questions

- Does each dependency point inward? Is the public surface deliberate?
- Is input parsed once, before the domain logic?
- Is each task, client, session and file closed on every path?
- Can an operator see a failure without seeing private data?
- Does a test prove behavior and failure, and not the order of calls?
- Does the change add a dependency, a suppression, a compatibility promise or a new way to fail?

## Common Mistakes And Forbidden Patterns

- A formatter directive for a personal preference.
- A one-letter name outside a very small scope.
- A call such as `send(order, True)` that nobody can read.
- One function that validates, decides and does I/O.

## Verification And Proof

```bash
make format-check lint types
```

Read a changed public interface as its first caller.

Related: [package design](package-design.md), [PR review checklist](../checklists/pr-review.md).
