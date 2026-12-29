# Data Modeling

Domain types that keep their meaning across the database and the wire.

## Default Approach

Model domain facts explicitly. Translate them at each boundary.

### Domain Values

- Use readonly object types, and a discriminated union for finite states. Two booleans can contradict each other.
- A value with an invariant comes from a function that validates it.
- Brand an identifier when a mix of two would be dangerous. See [type-system.md](type-system.md#generics-and-brands).
- A domain object contains no Fastify request, database row, React state or Zod type.

### Literal Unions

Derive the type from an `as const` list when you need the values at run time. Otherwise write a plain union:

```ts
export const ORDER_STATUSES = ["pending", "paid", "cancelled"] as const;
export type OrderStatus = (typeof ORDER_STATUSES)[number];
```

Do not use `enum`. It creates a runtime object, hides the wire value and validates nothing. The exception is a library that requires one. Convert it in that adapter.

### Absent Values

Missing, `null` and empty are different facts. Under `exactOptionalPropertyTypes`, `field?: string` permits omission, but not `undefined`.

- Use `field?: T` when omission has a meaning. Use `field: T | null` for a known empty value.
- Use a union when an update must keep, set or clear a value:

```ts
type DescriptionChange =
  | Readonly<{ kind: "keep" }>
  | Readonly<{ kind: "set"; value: string }>
  | Readonly<{ kind: "clear" }>;
```

`Partial<T>` is not a patch contract. It does not say which fields are immutable.

### Collections

- Expose `ReadonlyArray`, `ReadonlyMap` and readonly properties across a module boundary.
- `Readonly` is shallow. Copy nested input that you keep, and return no mutable alias.
- Return a new state from a transition: `{ ...order, lines: [...order.lines, line] }`. Mutate only for a measured reason.
- Use a `Set` for uniqueness and a `Map` for lookup. A plain object with external keys can hit a prototype key.

### Identifiers And Money

- The server creates identifiers with `randomUUIDv7()` from `node:crypto`. An identifier is opaque. Derive no permission and no order from it.
- Money is an integer in the minor unit plus an ISO 4217 code. The [HTTP contract](../../platform/http-contract.md#json) defines the wire form. Never use floating point. Define rounding at the business boundary.

### Results

Return a result when the caller must branch on an expected alternative. Keep the failures finite:

```ts
type Result<T, E> =
  | Readonly<{ ok: true; value: T }>
  | Readonly<{ ok: false; error: E }>;

type ReserveFailure =
  | Readonly<{ code: "out_of_stock"; available: number }>
  | Readonly<{ code: "unknown_sku" }>;
```

Throw a typed error when the database, the network or an invariant prevents an answer. Do not wrap every return value.

### Boundary Models And Evolution

- Keep the wire DTO, the database row and the domain model apart when their meanings differ. Parse, then map. The duplication costs less than a domain that follows a storage detail.
- A reader accepts the old shape before a writer requires the new one. See [contracts-and-compatibility.md](contracts-and-compatibility.md).
- Set a default in one mapper, not in the route, the database and the UI.

## Common Mistakes And Forbidden Patterns

- A database row or an API DTO as the domain type.
- A mutable array or map that two owners share.
- A locale-formatted value in storage.
- A brand that comes from an unchecked assertion.

## Verification And Proof

- Construction tests cover valid values and each violated invariant.
- Transition tests prove that an impossible combination cannot exist. The type check proves that each union is handled completely.
- Mapping tests cover omission, `null`, empty, limits and unknown members. A round trip keeps the meaning.
- Where versions overlap, test the old reader with the new writer, and the reverse.

Related: [serialization](serialization.md) and [database](../services/database.md).
