# Type System

Strict types inside, runtime schemas at the edge.

## Default Approach

A schema establishes trust at the boundary. After that, the compiler proves the relationships.

### Strict Baseline

- Use the complete strict set of [project-setup.md](project-setup.md) and type-aware lint. Do not weaken an option for one file or dependency. Isolate the exception and document it.
- Untrusted input is `unknown`. Parse or narrow it before use.
- `any` is forbidden. The exception is a third-party boundary with a local wrapper and a reason on the suppression.

### Finite States

Use a discriminated union, and make a missing case a compile error:

```ts
type PaymentState =
  | Readonly<{ kind: "pending"; submittedAt: Date }>
  | Readonly<{ kind: "settled"; receiptId: string }>
  | Readonly<{ kind: "failed"; reason: string }>;

function assertNever(value: never): never {
  throw new Error("unhandled payment state", { cause: value });
}

export function describePayment(state: PaymentState): string {
  switch (state.kind) {
    case "pending":
      return `submitted ${state.submittedAt.toISOString()}`;
    case "settled":
      return `receipt ${state.receiptId}`;
    case "failed":
      return state.reason;
    default:
      return assertNever(state);
  }
}
```

- Use `never` to prove that a branch is impossible, not to hide a missing behavior.
- Use `satisfies` to check a literal and keep its exact type, for example `{ billing: "never" } as const satisfies Record<Dependency, RetryClass>`.
- A type predicate or assertion function makes a real runtime check.
- Do not test truthiness when `0`, `false` or `""` has a meaning.

### Assertions

- `as T` validates nothing. At a boundary, parse with Zod. Elsewhere, assert only after a runtime check that TypeScript cannot express, and comment the invariant.
- The non-null assertion `!` is forbidden in production code.
- Indexed access can be `undefined` under `noUncheckedIndexedAccess`. Handle it.

### Generics And Brands

- Add a type parameter only when it relates an input to an output. Constrain it as narrowly as the operation needs.
- Two types with the same shape are interchangeable. Brand an identifier when a mix would be dangerous. The module that owns the brand owns its only constructor:

```ts
import { z } from "zod";

declare const widgetIdBrand: unique symbol;
export type WidgetId = string & { readonly [widgetIdBrand]: true };

const widgetIdSchema = z
  .uuid()
  .transform((value): WidgetId => value as WidgetId);

export function parseWidgetId(input: unknown): WidgetId {
  return widgetIdSchema.parse(input);
}
```

### Unknown Input

`JSON.parse` returns `any`. Assign it to `unknown`, then parse:

```ts
const decoded: unknown = JSON.parse(json);
return commandSchema.parse(decoded);
```

### Negative Proof

`@ts-expect-error` fails when the expected error disappears. Use it only in a test that proves a misuse stays rejected:

```ts
// @ts-expect-error plain strings are not validated WidgetId values
await loadWidget("550e8400-e29b-41d4-a716-446655440000");
```

### Declarations

- Prefer a local wrapper to global declaration merging. Put a framework augmentation in one named file that `tsconfig.json` includes, and test that the property exists at run time.
- A published declaration is part of the API. Write the public return types, leak no private dependency type, and install the packed package in a smoke test.

## Common Mistakes And Forbidden Patterns

- `@ts-ignore`, or `as unknown as T` to silence a design error.
- Optional properties where a discriminated state is necessary.
- A caught value used as an `Error` without a check.
- A conditional type that makes a call site or a diagnostic unreadable.
- A weaker compiler option because of a noisy dependency. `skipLibCheck` covers it.

## Verification And Proof

- `tsc --noEmit` passes with every strict option. ESLint reports no unsafe value, floating promise or missing case.
- Negative tests cover each public API whose misuse must stay rejected.
- Boundary tests reject malformed `unknown` values.
- The public declarations contain no private type.
- Each suppression names the rule and the invariant, on the smallest line.

Related: [data modeling](data-modeling.md), [serialization](serialization.md), and [linting](../quality/linting.md).
