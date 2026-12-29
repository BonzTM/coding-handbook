# Serialization

Rules for turning domain values into JSON and back without letting either one shape the other.

## Default Approach

Use `serde` with `serde_json`. Define wire types in the adapter. Never derive `Serialize` or `Deserialize` on a `core` type.

### Separate Wire Types

```rust
/// A widget as clients see it. The tenant is implied by the token.
#[derive(Debug, Serialize)]
pub(crate) struct WidgetResponse {
    id: String,
    name: String,
    created_at: Timestamp,
}

impl From<Widget> for WidgetResponse { /* one explicit mapping */ }
```

- The mapping is the only place where the two shapes meet. A renamed domain field cannot change the API.
- The mapping also decides what to leave out. `tenant` never reaches the client.
- Keep wire types `pub(crate)`. They are not part of the crate's Rust interface.

See [`http/widgets.rs`](../reference/exampleservice/crates/service/src/http/widgets.rs).

### Field Rules

- Use `snake_case` names, which match Rust's. If an API needs `camelCase`, set `#[serde(rename_all = "camelCase")]` on every type of that API.
- Omit an absent value with `#[serde(skip_serializing_if = "Option::is_none")]`, or send `null`. Choose one for the API and document it.
- Never omit a required field because it is empty. An empty list is `[]`.
- Use `#[serde(default)]` on a request field when your own validation should report its absence. The reference does this so that one response lists every bad field.
- Tag enums that carry data: `#[serde(tag = "type")]`. Avoid `untagged`. Its errors do not say what was wrong.

### Decoding Untrusted Input

Decode in this order: limit the size, parse, then validate.

1. Limit the body with `DefaultBodyLimit`. Set the limit from configuration.
2. Parse into the wire type. Return one generic message on failure. `serde_json` errors describe your internal types.
3. Convert to a `core` type through its checked constructor. This step reports field errors.

- `serde_json` limits nesting to 128 levels. Do not turn that limit off.
- Unknown fields are ignored by default. Keep that for public APIs.
- Do not decode into `serde_json::Value` and pick fields out of it. Define the type.

### Numbers

- JavaScript cannot represent integers above 2^53 exactly. Send larger ones as strings.
- Send money as integer minor units with a currency code. Never send a float.
- Do not enable `serde_json`'s `arbitrary_precision` feature. Cargo merges features across the whole build, so it changes how other crates decode numbers.

### Error Responses

Every failure has the same shape:

```json
{
  "code": "validation_failed",
  "message": "the request has invalid fields",
  "fields": [
    { "field": "name", "code": "required", "message": "must not be empty" }
  ],
  "request_id": "01a2c2c9-1962-773c-a2a0-578870b5c305"
}
```

- `code` is a stable value that clients branch on. It is more specific than the status: two 404 responses can have different codes.
- `message` is for people and may change.
- `fields` appears only for validation failures.
- `request_id` lets a user quote a failure and an operator find its log lines.
- A 5xx body never describes the cause. The log does.

One layer writes this body. See [errors-and-logging.md](errors-and-logging.md#one-place-renders-and-logs).

### Other Formats

- For gRPC, `prost` generates the wire types. Map them the same way.
- For storage, use columns. Use a JSON column only for data you never query by field, and give it its own versioned type.
- For signatures and hashes, do not hash JSON text. Field order and spacing vary. Hash the parsed values with a length prefix, as [`idempotency.rs`](../reference/exampleservice/crates/core/src/idempotency.rs) does.

## Common Mistakes And Forbidden Patterns

- `#[derive(Serialize)]` on a domain or database row type that a handler returns.
- `#[serde(flatten)]` for convenience. It disables `deny_unknown_fields` and makes the shape hard to see.
- `serde_json::to_string(&x).unwrap()` in a handler.
- A `SecretString` made serializable to satisfy a derive.
- A bare `{"error": "..."}` string.
- A response type that reuses the request type.

## Verification And Proof

- One test per response compares the exact text, as `create_then_get_returns_the_documented_shape` does. A renamed field then shows up in review.
- Tests cover malformed JSON, an oversized body, an unknown field, and a missing field.
- A property test shows that every decoder of outside input returns an error and never panics.

## Where To Go Next

- Evolving a shape: [contracts-and-compatibility.md](contracts-and-compatibility.md)
- Domain types behind the wire: [data-modeling.md](data-modeling.md)
