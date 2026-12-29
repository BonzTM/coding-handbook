# Recipe: Add Frontend Route

Use this when you add a page. Rules: [routing](../services/react-applications.md#routing). Copy the pattern of [router.tsx](../reference/examplefrontend/src/app/router.tsx).

## Files To Touch

- `src/routes/<name>-route.tsx` and its test; the router in `src/app/`; the navigation
- the feature in `src/features/<feature>/`, with its queries

## Steps

1. Define the path, the parameters, the search values, the title, and the forbidden and not-found pages.
2. Parse the URL values before use. Keep shareable state in the URL.
3. Load the page lazily when this splits the bundle in a useful place.
4. Add a loading state and an error boundary.
5. Read server state with TanStack Query, and pass its signal.
6. After navigation, set the title and the focus.
7. Confirm that the host answers an unknown API path or asset with a real 404, not with HTML.

```bash
npm test -- src/routes/<name>-route.test.tsx
npm run verify
```

## Invariants To Preserve

- The route contains no business rule, and no navigation starts during a render.
- A guard only helps the user. The server authorizes.

## Proof

- Router tests cover navigation, back and forward, the URL state, loading, success, forbidden, not-found and recovery.
- A real server answers a direct link. A memory router cannot prove this.
- The build output contains the expected chunk.
- `npm run verify` is green.
