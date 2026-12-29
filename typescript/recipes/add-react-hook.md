# Recipe: Add React Hook

Use this when reusable state belongs in a hook. Rules: [hooks](../services/react-applications.md#components-and-hooks). Copy the pattern of [the widgets hooks](../reference/examplefrontend/src/features/widgets/hooks/).

## Files To Touch

- `src/features/<feature>/hooks/use-<name>.ts` and its test, or `src/hooks/` for shared behavior
- its call sites and their tests
- an adapter in `src/lib/` when the hook calls an external system

## Steps

1. Name the one behavior that the hook owns. Do not extract a hook to shorten JSX.
2. Compute derived values in the render. Do event work in the event handler. Use an effect only for an external system.
3. List every dependency. Change the design instead of suppressing the rule.
4. Abort your own request in the cleanup, or pass the signal of TanStack Query.
5. Return a small readonly result and typed actions.

```bash
npm test -- use-<name>.test.tsx
npm run verify
```

## Invariants To Preserve

- Call a hook only at the top level of a component or a hook.
- TanStack Query owns server state. The hook has no module state and no singleton cache.
- Each subscription, timer, observer and request has a cleanup.
- Somebody observes every promise.

## Proof

- Tests cover the first render, a changed input, an action, an error, and the unmount with one cleanup for each setup.
- An error and a cancellation give different results.
- The hooks rules pass without a suppression.
- `npm run verify` is green.
