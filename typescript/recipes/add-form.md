# Recipe: Add Form

Use this when a React feature sends user input. Rules: [forms](../services/react-applications.md#forms) and [mutations](../services/frontend-data-and-state.md#mutations). Copy [widget-form.tsx](../reference/examplefrontend/src/features/widgets/components/widget-form.tsx).

## Files To Touch

- the form component, its schema and its mapper in `src/features/<feature>/`, and a mutation hook
- component tests and MSW handlers
- the API contract when the request changes

## Steps

1. Write the Zod schema: fields, limits, normalization, and the meaning of an empty value.
2. Parse on submit. Map the values to the request.
3. Connect each error with its control. Move the focus to the first invalid control or to a summary. Keep the input.
4. Create one idempotency key for each set of values. Keep it until the request succeeds.
5. Invalidate only the affected queries.
6. Test an accepted, rejected, malformed, aborted and failed request with MSW.

```bash
npm test -- src/features/<feature>/<name>-form.test.tsx
npm run verify
```

## Invariants To Preserve

- The server validates and authorizes again.
- The page never shows a server detail or a rejected sensitive value.
- A mutation retries only with an idempotency key.
- The browser storage does not keep the input without a [data review](../../platform/process/data-handling.md).

## Proof

- Tests cover the keyboard, validation, focus, submit, failure and a second submit.
- A double click sends one request.
- The accessibility rules pass.
- `npm run verify` is green.
