# Recipe: Add React Component

Use this when you add one component. Rules: [components](../services/react-applications.md#components-and-hooks) and [accessibility](../services/react-applications.md#accessibility). Copy the pattern of [the widgets feature](../reference/examplefrontend/src/features/widgets/components/).

## Files To Touch

- `src/features/<feature>/components/<name>.tsx` and its test, or `src/components/` for a shared component
- styles, and the route or feature that uses it

## Steps

1. Keep the component in its feature until a second consumer exists.
2. Define readonly props in domain words, and callbacks for the intent of the user.
3. Show each state that applies: loading, empty, error, disabled and success.
4. Give each control a name, a visible focus and keyboard behavior. Use native HTML before ARIA.
5. Handle the result of an asynchronous callback.
6. Document a behavior that is not obvious.

```bash
npm test -- <name>.test.tsx
npm run verify
```

## Invariants To Preserve

- Props contain no transport, cache or mutable object.
- Server state stays in TanStack Query. No raw HTML, no secret, and no guard as authorization.

## Proof

- Tests use the pointer and the keyboard, find controls by role and name, and cover each state and the way out of an error.
- An effect is tested with a rerender and an unmount.
- The hooks and accessibility rules pass without a warning.
- `npm run verify` is green.
