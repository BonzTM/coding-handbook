# Frontend Data And State

Who owns each piece of state in a React application.

## Default Approach

| State | Owner |
|---|---|
| server data | TanStack Query |
| route, filter, sort, page, shareable selection | the URL |
| input, open or closed, selection | the component |
| anything that other state determines | nobody. Compute it during the render. |
| client state that features share | a narrow context, after the need is proven |

Do not copy query data into local state. Redux or a state machine needs an [ADR](../../platform/process/decision-records.md).

### API Client

Copy [http-client.ts](../reference/examplefrontend/src/lib/api/http-client.ts).

- The client calls only its own origin, below `/api/`. The [browser rule](../operations/security.md#browser-applications) explains why.
- One client owns the address, headers, timeout, abort, content type, response size, problem parsing and Zod validation. Parse with `z.object`, never with `z.strictObject`, and read an enum with [tolerantEnum](../foundations/serialization.md#unknown-enum-values).
- It returns parsed data or a typed problem, and it keeps an abort apart from an HTTP problem. Branch on the problem `code`. Show `requestId` with an unexpected error.
- Pass the `signal` of the query function to `fetch`.
- A lost session goes to the login once. It must not start a refresh loop.

### Queries

```tsx
export const widgetKeys = {
  all: ["widgets"] as const,
  detail: (id: string) => ["widgets", "detail", id] as const,
};

export function useWidget(id: string) {
  const api = useWidgetsApi();
  return useQuery({
    queryKey: widgetKeys.detail(id),
    queryFn: ({ signal }) => api.get(id, signal),
  });
}
```

This is [widget-queries.ts](../reference/examplefrontend/src/features/widgets/hooks/widget-queries.ts).

- A key contains every input that changes the result, for example the filter, the tenant and the locale. It contains no secret and no unstable object.
- Set `staleTime`, garbage collection, retry and refetch explicitly in [query-client.ts](../reference/examplefrontend/src/app/query-client.ts), from the needs of the product.
- Limit the retries. Never retry a client error, a denied request or an unsafe write.

### Mutations

- Send an `Idempotency-Key` with each create. Create the key once for each set of values, and keep it until the request succeeds. A new key for each click creates a second record after a timeout. The server forgets a key after 24 hours, so do not retry later.
- Validate the input, and return typed problems.
- On success, write the returned resource into the cache with `setQueryData`, and invalidate only the affected queries.
- An optimistic update needs a snapshot, a conflict policy, a rollback and tests. Do not show an effect that the server may reject, unless the product accepts this.
- Decide what happens to a running mutation when the user leaves the page.

### Loading And Errors

- Show these states differently: first load, background refresh, empty, stale with a warning, an error with a retry, and forbidden or not found.
- Keep usable data on the screen during a refresh.
- Report an error once, where somebody can act. Show a safe message.

### Persistence

- Do not persist the query cache by default. Persisted state needs a classification, a version, an expiry, a migration, a privacy review and removal at logout.
- Never store a token or a sensitive record in the browser storage.
- Hydrated data is untrusted. Prove that the server and the client use the same schema, keys and timestamps.

## Common Mistakes And Forbidden Patterns

- Invalidation of everything after each mutation.
- One branch for loading, empty and error.

## Verification And Proof

- Tests cover each state above, a malformed response, a retry and cancellation.
- Different inputs, tenants and users never share a key. A logout or a new user clears the cached data.
- Mutation tests cover success, validation, conflict, invalidation and the rollback.
- A failed create, sent again without a change, uses the same idempotency key.
- MSW checks each request. See [testing.md](../quality/testing.md#msw).

Related: [React applications](react-applications.md) and [serialization](../foundations/serialization.md).
