# Typing Discipline

Static types that make boundaries explicit.

## Default Approach

mypy strict is the gate. [Linting](../quality/linting.md#mypy) owns its settings. Annotate every public and cross-layer boundary, and let mypy infer local values. A type does not validate input. Pydantic does.

### Any

- A public function, a decorator, a port, a mapping, a setting, a query result and a client response contain no `Any`.
- Take unknown data as `object`, narrow it, then build a typed value.
- For a package without types, add a stub package or a narrow adapter.

### Optional

- `T | None` says that absence is part of the contract. Do not use it for an attribute that is set later.
- When omitted, `None` and a value differ, use a sentinel.

```python
UNSET = sentinel("UNSET")

def update_name(value: str | None | UNSET = UNSET) -> None: ...
```

`sentinel` is a builtin that [Python 3.15 added](https://docs.python.org/3/whatsnew/3.15.html). A library with a lower floor uses an `Enum` with one member. Use such an enum also when the value crosses a module.

### Protocols

The consumer defines a `Protocol` for what it needs, in its own module. See [package design](package-design.md#ports). Use an abstract base class only for shared implementation, registration or explicit identity.

### Shapes

| Shape | Use for | Not for |
|---|---|---|
| dataclass | a domain value with rules | parsing untrusted input |
| Pydantic model | HTTP, settings and messages | `core` |
| `TypedDict` | an API of a library that takes a dictionary | a value that travels through layers |
| `NewType` | identifiers that a caller could swap | validation |

### Generics And Overrides

- Use the type parameter syntax: `def first[T](items: Sequence[T]) -> T`, `type Alias = ...`.
- Write the concrete code first. Make it generic when a second real use exists. Bound a type variable to the operations that you use.
- Mark an override with `typing.override`, so that a renamed base method fails the gate.
- Return `Self` from an alternative constructor or a fluent method that returns the concrete subclass.

### Decorators

A decorator keeps the signature with `ParamSpec` and a type variable, or accepts one narrow callable type. Use `functools.wraps`. An untyped decorator removes the types of every function that it wraps.

### Casts And Suppressions

`cast()` checks nothing at run time. Each one has a comment that names the fact that mypy cannot see. [Linting](../quality/linting.md#suppressions) has the rules for `# type: ignore`. Remove one when the library is fixed.

### Libraries

A typed library ships `py.typed`, as [PEP 561](https://peps.python.org/pep-0561/) requires. Check the public names, overloads and package data on the installed wheel, not on the checkout.

## Common Mistakes And Forbidden Patterns

- `Callable[..., Any]` or a bare `dict` at a boundary.
- `cast()` as validation.
- A `Protocol` beside its implementation, or an abstract class for each adapter.
- A public name that is lost because a re-export is implicit.

## Verification And Proof

```bash
make types
uv build
```

For a library, install the wheel in an empty environment and run mypy on a small caller.

Related: [data modeling](data-modeling.md), [serialization](serialization.md).
