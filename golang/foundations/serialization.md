# Serialization

How Go code reads and writes JSON. The names, formats, error shape and list shape are in the [HTTP contract](../../platform/http-contract.md).

## Default Approach

- Use `encoding/json/v2`. [ADR 0004](../decisions/0004-strict-json-v2.md) has the reasons.
- Declare a separate type for each body in the transport package, and map it by hand. A type of `internal/core` has no tags.
- Give every field an explicit `json` tag.

### Read

```go
var body createWidgetRequest
if err := json.Unmarshal(raw, &body, json.RejectUnknownMembers(true)); err != nil {
	return invalidBody(err)
}
```

| Input | Unknown members |
|---|---|
| request that this service owns | reject |
| response of another service | ignore |
| event | ignore |

- The body is limited before anything reads it. See [http-services.md](../services/http-services.md#server-limits).
- Decoding checks the form. The use case checks the rules.
- Use a pointer when "absent" and "zero" have different meanings.
- Do not send the text of a decoder error to the client. It names Go types.

### Write

- Write every documented member. Use `omitzero` only when the contract says that the member can be absent. In `encoding/json/v2`, `omitempty` drops only empty text, `null`, `{}` and `[]`. It keeps `0`, `false` and a zero time.
- A nil slice becomes `[]`. A nil pointer becomes `null`.
- `time.Time` in UTC encodes as RFC 3339 with `Z`.
- An integer above 2^53 is a string: `json:",string"`.
- Money is an integer in the minor unit plus a currency. Never use `float64`.

### Custom Encoding

Put `MarshalJSON` only on a small type that exists for the wire. Prefer `MarshalText` and `UnmarshalText`, because they also work for map keys, query parameters and settings.

## Common Mistakes And Forbidden Patterns

- A core type or a generated database type in a response.
- `encoding/json` for untrusted input. It accepts a duplicate member and another spelling of a name.
- `map[string]any` for a body with a known shape.
- A tag that a rename of the field changed.

## Verification And Proof

- The response tests validate each body against `api/openapi.yaml`.
- Tests send an unknown member, a duplicate member, a wrong type, a second value after the first and an empty body. Each one gets a 400.
- A client or consumer test adds an unknown member and succeeds.
