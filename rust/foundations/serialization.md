# Serialization

How domain values become JSON and back without letting either shape the other. The [HTTP contract](../../platform/http-contract.md#json) owns names, dates, money, large integers, and `null`.

## Default Approach

Use `serde` with `serde_json`. Define wire types in the adapter. Never derive `Serialize` or `Deserialize` on a `core` type.

### Separate Wire Types

```rust
/// A widget as clients see it. The tenant is implied by the token.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WidgetResponse {
    id: String,
    name: String,
    created_at: Timestamp,
}

impl From<&Widget> for WidgetResponse { /* one explicit mapping */ }
```

- The mapping is the only place where the two shapes meet. A renamed domain field cannot change the API, and `tenant` never reaches the client.
- Keep wire types `pub(crate)`. They are not part of the crate's interface.

See [`http/widgets.rs`](../reference/exampleservice/crates/service/src/http/widgets.rs).

### Field Rules

- Set `rename_all = "camelCase"` on every wire type.
- Send `null` for "known to be empty". Do not use `skip_serializing_if` on a documented property.
- Tag enums that carry data: `#[serde(tag = "type")]`. The errors of `untagged` do not say what was wrong.
- In a type that you read as a client, map an unknown value to a safe one with `#[serde(other)]`. A new value of the server would otherwise break the client.

### Decoding Untrusted Input

1. Limit the size of the body.
2. Parse into the wire type. Never send the text of a `serde_json` error. It names your types and quotes the value.
3. Convert to a `core` type through its checked constructor. This step reports the field errors.

- `serde_json` limits nesting to 128 levels. Do not turn that limit off.
- Do not decode into `serde_json::Value` and pick fields out of it. Define the type.
- How a server reports unknown properties is in [http-services.md](../services/http-services.md#bodies-and-queries). A client and an event consumer ignore them.

### Numbers

Do not enable the `arbitrary_precision` feature of `serde_json`. Cargo merges features across the build, so it changes how other crates decode numbers.

### Other Formats

- For gRPC, `prost` generates the wire types. Map them the same way.
- For storage, use columns. Use a JSON column only for data you never query by field, and give it its own versioned type.
- Do not hash JSON text, because the order of fields and spaces vary. Hash the parsed values with a length prefix, as [`idempotency.rs`](../reference/exampleservice/crates/core/src/idempotency.rs) does.

## Common Mistakes And Forbidden Patterns

- `#[derive(Serialize)]` on a domain or database row type that a handler returns.
- `#[serde(flatten)]` for convenience. It hides the shape and disables `deny_unknown_fields`.
- `serde_json::to_string(&x).unwrap()` in a handler.
- A `SecretString` made serializable to satisfy a derive.
- A response type that reuses the request type.

## Verification And Proof

- One test per response compares the exact text, as `create_then_get_returns_the_documented_shape` does. A renamed field then shows up in review.
- Tests cover malformed JSON, an oversized body, an unknown, a missing, and a wrongly typed field.
- A property test shows that every decoder of outside input returns an error and never panics.

Evolving a shape: [contracts-and-compatibility.md](contracts-and-compatibility.md). Domain types: [data-modeling.md](data-modeling.md).
