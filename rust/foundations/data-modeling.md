# Data Modeling

Per-type decisions that let the compiler reject invalid data: newtypes, enums, options, and collections.

## Default Approach

Parse input once at the boundary into a type that cannot hold an invalid value. Code behind the boundary then needs no checks.

### Newtypes For Identifiers And Constrained Values

Wrap every identifier and every value with a rule. Keep the field private. Make the checked constructor the only way in.

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WidgetName(String);

impl WidgetName {
    pub fn parse(raw: &str) -> Result<Self, FieldViolation> { /* check length and characters */ }
    pub fn as_str(&self) -> &str { &self.0 }
}
```

- The compiler rejects `get(widget_id, tenant_id)` when the order is wrong. Two `&str` arguments would accept it.
- A function that takes `WidgetName` needs no validation and no error path for it.
- Do not implement `Deref`, `From<String>`, or a public field. Each one opens a way around the constructor.
- Rows read from the database go through the same constructor. A corrupt row then fails where it is read. See [`widgets.rs`](../reference/exampleservice/crates/service/src/db/widgets.rs).

### Report Every Violation Together

A conversion from the wire type to a command validates all fields and returns the full list, so a client fixes one request instead of five. See `TryFrom<CreateWidgetRequest>` in [`http/widgets.rs`](../reference/exampleservice/crates/service/src/http/widgets.rs). The violation carries a field name, a code from a closed enum, and a message that is safe to return.

### Enums For Alternatives

Use an enum when a value is one of several cases. Put the data inside the case that owns it.

```rust
// Wrong: four combinations, two of them meaningless.
struct Auth { enabled: bool, issuer: Option<String> }

// Right: only the two valid cases exist.
enum AuthConfig { Disabled, Tokens(TokenConfig) }
```

- Match exhaustively on your own enums. A `_` arm hides the case someone adds next month.
- Add `#[non_exhaustive]` to public enums and error types that may grow. Callers outside the crate must then handle unknown variants, and adding one is not a breaking change.
- Give each enum an explicit text form for storage and wire use. Do not store the discriminant. Its meaning changes when variants move.
- Parse unknown text into an error or a deliberate default. `Role::parse` returns `None`, so an unknown role grants nothing.

### Optional Values

- `Option<T>` means the value can be absent. Never use an empty string, zero, or a date in 1970 to mean absent.
- Avoid `Option<Option<T>>` in the domain. To tell "absent" from "null" in a PATCH body, use a small enum with `Keep`, `Clear`, and `Set(T)`.
- Replace several `Option` fields that are set together with one `Option<Struct>`.
- Convert `Option` to `Result` where absence becomes a failure: `.ok_or(WidgetError::NotFound)?`.

### State Machines

When operations are valid only in some states, model each state as its own type and make each transition consume the previous one. Limit this to short protocols with a real misuse risk, such as an acknowledged delivery. For a record whose state lives in a database row, use an enum and check the transition in one function.

### Identifier Generation

- Generate identifiers on the server with `uuid::Uuid::now_v7()`. Version 7 values sort by creation time, so inserts stay near the end of the index. `core` gets them from the same trait as the clock, so tests are deterministic.
- Accept a client-chosen identifier only when the client owns the identity. Validate it and enforce uniqueness in storage.
- Do not expose sequential integers. They reveal volume and invite enumeration.
- A UUID is not a secret. Create tokens with a cryptographic random source.

### Numbers And Money

- Pick the integer width that matches the domain. Use `NonZeroU32` when zero is invalid.
- Convert with `From` when the conversion cannot fail and `TryFrom` when it can. Clippy reports `as` conversions that can truncate or change sign.
- Integer overflow panics in debug builds and wraps in release builds. Use `checked_*` or `saturating_*` on any value a caller influences.
- Store money as [integer minor units](../../platform/http-contract.md#json) with a currency code. Adopt `rust_decimal` only for rates and allocation, with a decision record.

### Collections

- Use `Vec` first. Use `HashMap` for lookup and `BTreeMap` when order matters.
- `HashMap` iteration order is random on purpose. Sort before you compare or print.
- The default hasher resists collision attacks. Keep it for keys that come from outside. Use a faster one only for internal keys, after a benchmark.
- Reserve capacity when you know the length. `collect` does it for you from an iterator that knows its size.
- Bound every collection that grows with input.

## Common Mistakes And Forbidden Patterns

- A public field on a type that promises an invariant.
- `String` for an identifier in a `core` signature.
- A `validate()` method that callers must remember to call.
- A `status: String` field compared with string literals.
- `#[derive(Default)]` on a type whose default value is not usable.
- `unwrap_or_default()` on a parse result. It turns bad input into a plausible value.
- `value as u32` on an unchecked `i64`.

## Verification And Proof

- Each constructor has tests for the limits: empty, longest allowed, and one longer.
- Each parser of outside input has a property test that shows it never panics. See [../quality/testing.md](../quality/testing.md).
- Each enum that is stored or sent has a round-trip test and a test for an unknown value.
- `make lint` passes with no `as` conversion suppressed without a reason.

## Where To Go Next

- Wire types and their mapping: [serialization.md](serialization.md)
- Errors these constructors return: [errors-and-logging.md](errors-and-logging.md)
- Changing a published type safely: [contracts-and-compatibility.md](contracts-and-compatibility.md)
