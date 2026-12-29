# Data Modeling

Domain types that carry their own rules.

## Default Approach

Make an invalid state hard to construct. An adapter parses untrusted input and then builds plain typed values. A domain type does not depend on Pydantic, FastAPI or SQLAlchemy.

### Value Objects

Use `@dataclass(frozen=True, slots=True)`. `slots` rejects a misspelled attribute.

```python
@dataclass(frozen=True, slots=True)
class Money:
    amount_minor: int
    currency: str

    def __post_init__(self) -> None:
        if self.amount_minor < 0:
            raise ValueError("amount_minor must be non-negative")
```

- Check cheap rules over typed fields in `__post_init__`.
- Use a named factory, such as `Sku.parse(raw: str) -> Self`, when input is normalized or parsing can fail. It returns a complete value or raises one documented error.
- Raise a domain error when a caller branches on it. A `ValueError` is for a programming mistake and never reaches the wire unchanged.
- Do no I/O in a constructor. A rule that needs a query belongs in a use case.

### Values And Entities

A value is equal when all its fields are equal, and you replace it. An entity keeps its identity while its state changes, so define its equality on purpose. Change it only through named methods that check the transition. Hand a snapshot to another task or layer.

The database row does not define equality, lifetime or rules of the domain. Repositories map rows, and transport adapters map wire models. Do not add aliases, session state or validation methods to a domain type for an adapter.

### Identifiers

```python
OrderId = NewType("OrderId", UUID)
CustomerId = NewType("CustomerId", UUID)
```

`NewType` stops a caller from swapping two identifiers, and it costs nothing at run time. Create identifiers with `uuid.uuid7()`. Parse an incoming one to `UUID` in the adapter first. Write a wrapper class only for an identifier with real behavior.

### Enums

- Use `Enum` for an internal state, and `StrEnum` for a value that is stored or sent.
- Write every value. Never use `auto()` or the order of members for a stored value.
- A command with an unknown value is rejected. A consumer of another service keeps or maps an unknown value, and does not treat it as a known one.
- A new member of a published enum is a contract change.

### Absence

| Model | Use when |
|---|---|
| `T \| None` | the value can really be absent |
| an enum or a state type | absence has its own behavior |
| a private sentinel | omitted, null and a value differ while an adapter parses. Do not let it leave the adapter. |
| a default | omitted and the default mean the same |

Do not use an empty string, zero or `False` for "absent", unless the domain treats them as equal.

### Collections

- Expose `tuple[T, ...]`, `frozenset[T]` or `Mapping[K, V]`. Copy a mutable collection before you keep it. Return a copy or an immutable view of an internal one.
- A frozen dataclass with a list is still mutable inside.
- Use `field(default_factory=list)` for an owned mutable field. Ruff `B006` catches a mutable default argument.

### Money

Use integer minor units plus a currency code, as [the wire contract](../../platform/http-contract.md#json) does. Never use `float`. Define the rounding where you convert, and test it. Use `Decimal` only when fractions of a minor unit or accounting rules require it, with a local rounding context.

## Common Mistakes And Forbidden Patterns

- A Pydantic or SQLAlchemy model as a domain entity.
- A mutable value that several tasks share.
- A type that is valid only after a second call.
- An amount without its currency.

## Verification And Proof

```bash
uv run mypy .
uv run pytest tests/unit/core
```

Test valid and invalid construction, equality, rounding, and the round trip of enums and identifiers. Add a type test that swaps two identifiers when a mistake would be costly.

Related: [typing discipline](typing-discipline.md), [serialization](serialization.md), [time](time.md).
