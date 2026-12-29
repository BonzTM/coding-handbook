# Serialization

How Python values become the shared JSON shapes.

## Default Approach

[The HTTP contract](../../platform/http-contract.md#json) owns casing, timestamps, identifiers, enums, money, null and list rules. [The event contract](../../platform/events.md) owns the envelope. This page owns the Pydantic mechanics.

### Order Of Parsing

1. Bound the body or message.
2. Decode it as UTF-8. Reject malformed text, and do not repair it.
3. Validate the complete model.
4. Map it to core values.

Core never calls `model_validate` and never receives a dictionary. Use the standard `json` module only for small internal data that needs no validation. Do not use two serializers for one surface.

### One Model For Each Direction

- An adapter owns its wire models. Map them once to core values. Never return a dataclass or an ORM row.
- A request model that this service owns inherits from `RequestModel`. It sets `extra="forbid"`, `strict=True` and `validate_by_name=False`.
- A model for a response or event of another service sets `extra="ignore"` and `strict=True`. It validates only the fields that it uses.
- Do not use one model for both.

```python
class CreateWidgetRequest(RequestModel):
    display_name: str = Field(min_length=1, max_length=64)
    owner_id: Identifier
    due_at: Instant
    size: Annotated[Size, Field(strict=False)]  # a StrEnum
```

WARNING: FastAPI validates parsed JSON, not JSON text. Strict mode then refuses the text form of a `UUID`, a `datetime`, an enum or a `Decimal`, and every valid request fails. Use `Identifier` and `Instant` from [`dto.py`](../reference/exampleservice/src/exampleservice/api/http/dto.py), and `Field(strict=False)` for the others. `Instant` also refuses a number, which Pydantic would read as a Unix time. `model_validate_json()` on a response or an event does not have this problem.

Strict mode stops Pydantic from turning `"1"` into `1`, which hides a defect of the sender. A normalization, such as trimming, is a named rule with a test. Pydantic documents [`extra`](https://docs.pydantic.dev/latest/api/config/#pydantic.config.ConfigDict.extra) and [strict mode](https://docs.pydantic.dev/latest/concepts/strict_mode/).

### Names

Put `alias_generator=to_camel` and `validate_by_name=True` in one base class. Always dump with `by_alias=True`. FastAPI does this for returned models. A hand-built `Response` must do it itself.

The generator derives the wire name from the Python name, so a rename in Python changes the contract. The exact-key tests catch this. Set an explicit alias when the generated name is wrong, for example for an acronym. Do not accept an old and a new spelling at the same time, because that publishes two contracts. For the same reason a request model does not accept the Python name.

### Presence

- `T | None` allows null. It does not make a field optional. Decide both.
- Emit every documented field. An empty collection is `[]`.
- When omitted and null differ, for example in a partial update, read `model_fields_set` in the adapter and map to an explicit command.

### Values

- Convert to UTC before you build a model. Pydantic writes an aware UTC `datetime` with `Z`. Use `Instant` in a request and `AwareDatetime` in a consumed model, because a plain `datetime` accepts a naive value.
- Give every string, number and collection a bound in the model, and align it with the column. Reject a large value before you normalize it.
- Send binary data with its own content type, or as a base64 field with a limit on the decoded size.
- Name the unit of a duration (`timeoutMillis`) and convert it once to `timedelta`.
- Use `float` only for a measurement. Reject NaN and infinity.
- Promise an order only on purpose. Sort a set before you send it.
- Use `Decimal` only for a contract that needs fractions. Send it as a string, and state its precision and rounding.
- A polymorphic body needs a discriminated union. Do not guess from the fields that are present. Add a member only after consumers handle an unknown one.
- If a custom validator accepts less than the generated schema says, describe the rule in the field description and test it.

### Unknown Enum Values

A new value from another service must not break this one. [Map it to a safe default](../../platform/http-contract.md#versions-and-compatibility), and never treat it as a success or a permission. An enum of our own request model keeps rejecting it.

```python
class StockState(StrEnum):
    AVAILABLE = "available"
    SOLD_OUT = "sold_out"
    UNKNOWN = "unknown"

    @classmethod
    @override
    def _missing_(cls, value: object) -> Self | None:
        return cls.UNKNOWN if isinstance(value, str) else None
```

### Validation Failures

`api/http/problems.py` translates Pydantic error types to the shared field codes. Add a row to its table when you use a new constraint. Never return Pydantic's own errors.

### Unsafe Formats

- Never use `pickle` across a trust boundary. It [can run code](https://docs.python.org/3/library/pickle.html).
- Use `yaml.safe_load`, and `defusedxml` for untrusted XML.

## Common Mistakes And Forbidden Patterns

- A dictionary, a wire model or an ORM row inside `core`.
- Omitted, null and default treated as one state.
- Money as `float`.
- A naive or local datetime on the wire.
- `model_dump()` without `by_alias=True` on a public shape.
- A strict consumer that rejects an added property.
- A fixture that was regenerated without a contract review.

## Verification And Proof

```bash
uv run pytest tests/unit/api/http/test_contract.py
make openapi && git diff --exit-code api/openapi.json
```

Assert exact keys for a success, a list and a validation failure, and compare them with `tests/platform-fixtures/`. Prove that a value survives the round trip from core to JSON and back, including enums, timestamps and money. Parse a consumed shape with one added property.

Related: [data modeling](data-modeling.md), [contracts and compatibility](contracts-and-compatibility.md).
