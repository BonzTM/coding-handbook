# Serialization

From untrusted wire values to typed domain values, and back.

## Default Approach

Decode to `unknown`, parse with Zod, and map to a domain type. The [HTTP contract](../../platform/http-contract.md) and the [event contract](../../platform/events.md) own the JSON rules.

### Boundaries

- Write a schema for each request, response, message, configuration file and third-party payload.
- Check the size before you parse. Bound the values and the nesting.
- The producer owns the contract. Each consumer validates its input.
- Infer the transport type from the schema. The inferred type does not replace the parse.

### Unknown Members

| Constructor | Unknown member | Use for |
|---|---|---|
| `z.strictObject` | rejected | request bodies that this service owns, and configuration |
| `z.object` | dropped | responses, events, claims and provider metadata |
| `z.looseObject` | kept | a relay that must forward members that it does not know |

A strict response or event parser turns every added property into an outage of the consumer. With `z.looseObject`, state who owns the unknown members. Do not use it to avoid a schema change.

### Unknown Enum Values

`z.enum` in a response or an event rejects the complete document when the producer adds a value. Read it with [tolerantEnum](../reference/examplefrontend/src/lib/api/tolerant-enum.ts), for example `tolerantEnum(["active", "retired"], "unknown")`. Choose a fallback that is safe to show and that permits no action. Keep `z.enum` for requests and configuration. See the [HTTP contract](../../platform/http-contract.md#versions-and-compatibility).

### Values That JSON Does Not Have

JSON has no `Date`, `bigint`, `Map`, `Set`, bytes, class or `undefined`. Convert each one in a mapper.

- `JSON.stringify` drops an `undefined` property without an error. Use `null` for a known empty value.
- `JSON.stringify` throws on a `bigint`. Send it, and every integer above the safe range, as a decimal string.
- Send bytes in a documented base64 variant.
- Send a map with other than string keys as an array of entries.

### Schema And Mapper

Keep the schema, the DTO type and the mappers in one file:

```ts
const decimalBigInt = z
  .string()
  .regex(/^(0|[1-9]\d*)$/)
  .transform((value) => BigInt(value));

export const widgetDtoSchema = z.object({
  id: z.uuid(),
  createdAt: z.iso.datetime({ offset: true }),
  sequence: decimalBigInt,
});

export type WidgetWireDto = z.input<typeof widgetDtoSchema>;

export function parseWidget(input: unknown): Widget {
  const dto = widgetDtoSchema.parse(input);
  return {
    id: parseWidgetId(dto.id),
    createdAt: new Date(dto.createdAt),
    sequence: dto.sequence,
  };
}

export function encodeWidget(widget: Widget): WidgetWireDto {
  return {
    id: widget.id,
    createdAt: widget.createdAt.toISOString(),
    sequence: widget.sequence.toString(10),
  };
}
```

- Parse first, then build the domain value. A failure then names the correct boundary.
- Normalize only what the contract documents. A silent trim, case change, zone change or coercion changes the intent of the user. Keep form coercion inside the form.
- Return safe problem details. Do not log the payload.

### Large Payloads

Set maximum bytes, records and time. For a stream, pass the signal, handle a truncated record and release the reader on every path.

## Common Mistakes And Forbidden Patterns

- `JSON.parse(value) as T`, or trust in a generic response type.
- A domain class in `JSON.stringify`. Its methods do not survive.
- A date without an offset, or in a locale format.
- `z.enum` for a value that another service owns.
- A large identifier as a number.

## Verification And Proof

- Tests cover valid, malformed, oversized, missing, `null`, boundary and unknown members, and an unknown enum value in a response or event.
- A golden fixture pins the names, the omission rules, the time format and large numbers. Assert the exact text. A round trip alone passes when both functions are wrong.
- Fixtures are small and synthetic. An old supported fixture still parses.
- A custom parser has property or fuzz tests with bounded input.
- Stream tests cover abort, truncation, the size limit and cleanup.
- No log and no error contains the rejected payload.

Related: [data modeling](data-modeling.md), [compatibility](contracts-and-compatibility.md), [testing](../quality/testing.md), and [Zod](https://zod.dev/api).
